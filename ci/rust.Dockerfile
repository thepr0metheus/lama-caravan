# The image of the CI job `rust` (.gitlab-ci.yml): the Rust of rust/rust-toolchain.toml with the tools the job's steps use, put in
# once, when the image is built, instead of downloaded by every job (issue #532: from 2026-11-05 to 2026-12-06, 21 jobs failed on such
# downloads). Built on the runner's machine from this file alone, with no context, under the tag scripts/check_ci_image.py holds to
# the file, the first 12 hex digits of its sha256:
#   docker build --tag localhost/caravan-ci/rust:<tag> - < ci/rust.Dockerfile
# Any change to this file, a comment too, is a new tag, built before the pipeline of its merge request runs.
#
# The base is pinned by its digest, the one the runner's machine already holds: a tag on Docker Hub moves. A new base: pull its tag
# on that machine and pin the digest `docker image inspect --format '{{index .RepoDigests 0}}' <image>` says. It is on Debian's
# older release: a program built on it runs on the newer one under the Python image, and not the other way round.
FROM rust:1.99.1-slim-bookworm@sha256:24707e70a4f1e23d9a7b25202ec43126d28a52294b96aad5c670df1fd1f1d400

# The base's toolchain has the compiler alone; clippy and rustfmt are the job's checks. The scout links statically: it runs on any
# Linux machine, whatever C library it has. Every component and target rust/rust-toolchain.toml asks for is put in here, or rustup
# fetches it in every job (scripts/check_ci_image.py). rustup's default downloader timed out in pipelines 850/851 while curl reached
# the same official files: the normal backend first, and the fallback still checks rustup's pinned versions, TLS and checksums.
RUN (rustup component add clippy rustfmt || RUSTUP_USE_CURL=1 rustup component add clippy rustfmt) \
 && (rustup target add x86_64-unknown-linux-musl || RUSTUP_USE_CURL=1 rustup target add x86_64-unknown-linux-musl)

# musl-tools: the C compiler of the static scout. python3: cargo starts every test binary through scripts/rust_test_runner.py (the
# root .cargo/config.toml), which gives it a time limit; the slim base has none. git and python3-venv: the scout's engine installer
# is tested on the machine's own tools, with no network (issue #222) — a repository fetched at its tag, a venv that pip installs a
# wheel into. Debian's versions are not pinned here, for Debian takes old ones off its mirror: they stay as the build found them.
RUN apt-get update -qq \
 && apt-get install -y -qq --no-install-recommends musl-tools python3 python3-venv git \
 && rm -rf /var/lib/apt/lists/*
