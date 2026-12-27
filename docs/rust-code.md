# How the Rust is written

The caravan is three programs in one Cargo workspace under `rust/`: the controller
(`caravan-admin`), the entry (`caravan-proxy`) and a machine's scout (`caravan-scout`). They run
on plain threads. The cell servers in `cells/` stay in Python, beside the models, under what those
models need.

The one requirement behind everything here: code that is easy to keep up. A rule that can be broken
by accident is held by the compiler or by a guard, not by an agreement.

## One full pipeline per merge request (#691)

The project uses [semi-linear merge commits](https://docs.gitlab.com/user/project/merge_requests/methods/).
The reviewed head must contain the latest protected `main`. The merge adds a commit with that same
tree, so the workflow runs only for `merge_request_event`. No branch push, schedule or web pipeline
substitutes for the MR. The optional manual scout recording is separate from the six required jobs.

1. Before relying on this workflow, read the project and protected branch via the GitLab API.
   Require `merge_method=rebase_merge`, `automatic_rebase_enabled=false`,
   `only_allow_merge_if_pipeline_succeeds=true`, no exception for skipped pipelines, no direct push
   (including deploy keys or overlapping rules), no force push and the repository's own CI file.
   [GitLab blocks missing and skipped pipelines by default with this merge check](https://docs.gitlab.com/user/project/merge_requests/auto_merge/#require-a-successful-pipeline-for-merge).
2. Run `git fetch origin main` and `git merge origin/main` in the feature branch. If it moved, run
   the checks again, push normally and review the new head. Never rebase or force push. Keep
   auto-merge off. The designated maintainer merges only after independent review of this exact SHA.
3. [MR pipelines use the source branch](https://docs.gitlab.com/ci/pipelines/merge_request_pipelines/).
   A green pipeline alone cannot guarantee its contents. Review the diff against protected main,
   especially the CI file, scripts, Cargo configuration, toolchain and images. A branch can remove
   its own guard. Verify the actual jobs independently from a trusted checkout of updated main,
   without running the branch's code. For the initial rollout, use the independently reviewed guard.
   Read the MR again immediately before merge. Require the same project, target main, reviewed SHA,
   successful head pipeline and no squash. Use the project ID, MR IID, reviewed SHA and head pipeline ID below.

   ```sh
   git merge-base --is-ancestor origin/main "$sha" &&
   glab api "projects/$project/pipelines/$pipeline/jobs?per_page=100" |
     python3 scripts/check_ci_merge.py --jobs "$project" "$mr" "$sha" "$pipeline"
   ```

   Stop on any error. The jobs API omits retried attempts by default. All six latest results must
   be mandatory successes in that MR pipeline. Check the job traces if the commands changed.
   Supply the reviewed SHA as the merge API's `sha` condition. If either branch moves, check again.
4. After merge, fetch main. Verify the merge commit's two parents are the previous main and the
   reviewed head, in that order. Compare `git rev-parse "$merge^{tree}" "$sha^{tree}"`. Require
   identical IDs and no push pipeline for the merge SHA on main. Stop further merges on a mismatch.

The job's three `cargo test` commands carry four settings that no other build has, to stay inside the
4096 MiB of its place. Local builds and Clippy keep theirs. The full test selection and the default
debug assertions stay. `check_ci_merge.py` pins the whole lines. The most memory held, the file cache
left out. The first three rows were measured on 2026-12-24 in a trial job of MR !1249, each with the
other two on; the fourth on 2026-12-25 in that of !1277, with the tests in two halves (below):

| Setting | Why | Without it | With it |
|---|---|---|---|
| `CARGO_PROFILE_TEST_DEBUG=line-tables-only` | Of the debug information, source lines for backtraces are enough (#691) | the build: 3847 MiB | 3161 MiB |
| `--config profile.test.package.admin.codegen-units=64` | The compiler has several parts of a crate in memory at once. The controller's are smaller in 64 than in the usual 16 (#759) | the build: 3872 MiB | 3161 MiB |
| `MALLOC_ARENA_MAX=8` | The C library gives threads heaps of their own, up to 8 for each core, and keeps in each what a test freed (#759) | the controller's tests: 549 MiB | 392 MiB |
| `--config profile.test.package.admin.debug=false` | The controller has the most lines, and only a backtrace reads them (#759) | the build: 2529 MiB | 2359 MiB |

A test that fails names its `file:line` with the last setting too. What is gone is the line of each of the controller's functions
in a backtrace, which the job prints only when `RUST_BACKTRACE` asks for one. A local `cargo test` has them.

The build of the test programs grows with the controller's code and its tests: 3168 MiB for the code of
2026-12-17 and 3827 MiB for that of 2026-12-24, both in 16 parts. 256 parts, `--jobs 2`, `--jobs 4` and a
compiler that gives memory back at once each held more than the 64 parts.

The controller's tests are built in two halves, never at the same time (#759), by three commands. The first builds
the program and the tests of the `tests/` folders and runs nothing: left to the second, the program would be compiled
beside the first half. The second builds and runs the whole workspace with the first half, the third the
controller's library with the second half. One compiler then holds the program and half of its tests. The most
memory held, the file cache left out, measured on 2026-12-25 in the trial job of MR !1277:

| The test programs | Memory | Time of the build |
|---|---|---|
| with all of the controller's tests | 3463 MiB | 31 s |
| in two halves, the program beside the first | 3074 MiB | 42 s |
| in two halves, the program before them | 2529 MiB | 61 s |

In the same job Clippy held 2478 MiB over all of the tests at once, and the two release builds 2869 MiB, then still with
the whole optimisation. The trial job of MR !1282, later that day, had both as they are now: Clippy in halves 1778 MiB, the
release builds 2586 MiB. So the release builds hold the most of the job, and they grow with the program, not with its tests.

Clippy reads the tests in the same halves (`scripts/ci_clippy.py`, #759): the programs, then every test with the
controller's first half, then the second half. A helper that both halves are built with is unused in the one whose tests do
not call it, 56 such things on that day, and the compiler sees one half at a time. So `dead_code`, `unused_imports` and
`unused_macros` do not refuse there, every other lint does, and the script refuses what no test calls. The commands that
build the halves print the same warnings and leave the word to the script. It refuses:

- at once, where the word of one run is enough: in a program, in another crate, in a module with the mark of one half, and
  in a method of a trait for a type (`impl … for …`), of which a half with no use for the type says nothing;
- else when the other half names it too, or names what it is a part of, or a thing it stands inside of. The compiler names
  the outermost thing that a half does not use and says nothing of what is inside. Inside is on the lines below the
  first, as `cargo fmt` writes them, or in the call of a macro that gives the thing its name.

What a macro writes stands where the macro is called: one macro, called in both halves, writes each its own. A run counts
when cargo ended with 0 and said that the build is finished and succeeded. A thing whose end is not seen stops the job.

So a helper nobody calls stops the job, as it did. `#[allow(dead_code)]` does not hide it: there is none in the workspace.
`scripts/test_ci_clippy.py` holds this on a crate the size of a hand, in the job with its real compiler.

Where the halves are not the whole. Locally `cargo clippy --locked --workspace --all-targets -- -D warnings` reads both at
once. Beside that `allow` the job differs from it in six places, and the workspace has none of them today. The job says
nothing, and the command does, of:

- an `impl` for a type of both halves that one macro writes in each of them: the two together do not compile, and
  `scripts/check_test_halves.py` does not read what a macro writes;
- what nobody uses inside of a thing whose name begins with `_`, a part of it or a thing in its body: of such a name the
  compiler says nothing;
- a thing that nobody uses in a body that a call gives to a macro, when the macro writes the first line of the function
  or of the `impl … for …`.

The job refuses, and the command does not:

- a field of a variant that one half makes and does not read, and the other reads and does not make;
- a part that a macro writes and one half alone uses, when the same call names another thing that this half does not use;
- what stands in a method of a trait for a type and one half alone uses, as a field of a type that the method returns
  behind a trait.

The features `half_one` and `half_two` of the `admin` crate each leave out the other half. With neither, as in a
local build, every test is there; with both, the crate does not compile.
A module of tests says its half on the line over its `#[cfg(test)]`:

| Folder of `admin/src` | Half | The line |
|---|---|---|
| `fleet`, `topology`, `routes` | the second | `#[cfg(not(feature = "half_one"))]` |
| everything else | the first | `#[cfg(not(feature = "half_two"))]` |

- A new test in a module that is there needs nothing.
- A new module gets its line from `python3 scripts/check_test_halves.py --fix`. Without the line it is in both
  halves and its tests run twice: nothing is lost, and the `checks` job names it.
- A test that neither half would run stops the `checks` job: one under a mark in `admin/tests`, which the first half alone
  builds, one that the crate's `Cargo.toml` ties to a half, or one in a file that a module of the other half opens by
  `#[path]`. So does a test outside of any module of tests.
- No command of the job reads both halves at once. So two things that only such a command would name stop the `checks` job:
  one file that a module of each half opens, which clippy calls `duplicate_mod`, and an `impl` in the code of one half for a
  type or a trait of both. With its like in the other half a local `cargo test` does not compile. Write a function that
  takes the type, or move the `impl` to the code of both halves.
- A helper that tests of both halves call is built in both. `BOTH` in that script names it, and `--fix` marks its
  own tests. A helper that is not named there breaks one half: `cargo check -p admin --tests --features half_one`,
  then the same with `half_two`, shows it before the job does.

Cache keys use `rust-scout-apart-64-parts-two-halves-light-release-bare-controller` with the same lock and toolchain
files. The first build under a new key is cold so the archive does not carry what no build uses again: the test
artifacts of before #691, those of the controller in 16 parts, some 680 MiB, those with all of its tests or with their
lines, the release programs with the whole optimisation and the scout's old build folder. The existing `rust-` cleanup still covers
old keys. Compare warm runs separately. Cargo's test-profile time covers all compiling targets, not just admin. The
container peak includes the file cache even below the limit. It cannot tell how much memory a job needs.

The job makes its two release builds at the same time, the controller and the proxy in `rust/target`,
the scout in `rust/target/scout` (#759). Two cargo commands on one build folder wait for each other,
so the scout's has a folder of its own. It lies inside the cached one, so one record of
`scripts/ci_rust_cache.py` covers both. The job waits for both and fails if either failed.
`scripts/test_ci_release_builds.py` runs that step with a stand-in for cargo.

Both release builds of the job go without the last optimisation: `CARGO_PROFILE_RELEASE_LTO: "off"` and
`CARGO_PROFILE_RELEASE_CODEGEN_UNITS: "16"` in its variables (#759, the owner, 2026-12-25). In the trial of
MR !1245 the two took 26 to 49 s so, and 127 to 139 s with the whole optimisation. Their programs are for
the checks alone. The delivery (`deploy/nas/release_ship.py`) builds with the release profile of
`rust/Cargo.toml`, fat LTO and one part. So an error that only the whole optimisation shows is seen after
the delivery and not here; `--back` returns the release before it. `check_ci_merge.py` pins the two
variables and that profile.

The `checks` job runs the scripts through `scripts/ci_checks.py`: the short ones four at a time,
`test_guards_fail.py` and `test_public_copy_guards.py` alone. A script therefore writes only into a
temporary folder of its own, or under a name no other script uses. `check_ci_merge.py` pins the whole
text of `ci_checks.py`, so a change of it needs the new hash there, in the same reviewed diff. The
program takes no other file of the tree into its own process: such a file is not pinned, and one that
ends its process would end the job, with nothing run and nothing red.

One machine runs every job, and it has other work, so all the jobs together get 12 GiB of its memory.
A job asks for a place by its tag in `.gitlab-ci.yml`, and a place lends it a fixed share (#759):

| Tag | Jobs | Places | Memory of a place | What such a job holds, the file cache left out |
|---|---|---|---|---|
| `docker` | `rust` | 1 | 4 GiB | 3.1 GiB |
| `docker-checks` | `checks` | 2 | 2 GiB | 1.2 GiB |
| `docker-light`, the default | `rust-conformance`, `rust-*-conformance`, `rust-scout-rerecord`, `mr-report` | 4 | 512 MiB | under 0.3 GiB |

One more place, 2 GiB, is for other projects. The light jobs wait for most of their time, so they do
not stand behind a build. `rust` has one place, so its cache is the one the last passed `rust` job
with the same lock and toolchain left. A new job takes a small place. One that needs more names its
tag, in `TAGS` of `check_ci_merge.py` too. The places and their memory are set on the runner's
machine (`limit`, `memory` and `concurrent` in its `config.toml`): this table repeats them.

A branch from before this change asks for `docker` for each of its jobs. There they run one at a
time, about 25 minutes, and the build of every other branch waits behind them: merge `main` into it.

For rollback, first restore the default-branch workflow rule alongside the MR rule in a reviewed
MR. Update the guard and its negative tests in that MR. Keep every MR check. Verify a successful
push pipeline on main after merge. Only then may an authorized maintainer restore the old merge
method. To revert one of the three settings of the tests, take it off the line, give the cache a new
prefix and change the guard and its tests to match, without weakening merge protection.

## Layers: a dependency goes only downwards

```text
rust/crates/
  admin     the controller: its documents, its fleet, the board's server
  proxy     the entry: every client's request, to any pool or model
  scout     one machine: its cards, its cells, its model cache, its report
  plumbing  what a program needs from its machine: HTTP out, a tool, a repeated pass
  files     the settings it reads, the journal and the state it writes
  net       connections: a model's machine over TCP, a provider over TLS
  rules     the caravan's rules, with no input or output at all
  wire      HTTP/1.1 on a socket; it knows nothing of the caravan
  os        what only the C library can say; the one place with `unsafe`
```

The compiler holds the boundary: `wire` cannot call `rules`, because it does not depend on it. The
guard holds the purity of `rules`: no file, socket, clock, thread or environment there. Time comes
in as a parameter, so a rule can be tested at any hour.

## Objects, in Rust

| The idea | In Rust |
|---|---|
| A class and its methods | `struct` and `impl`: state is a field with one owner |
| An abstract class | `trait`: a forgotten method does not compile |
| A registry of objects | a table of `Box<dyn Trait>`, not a third `else if` |
| "None", a swallowed error | `Option<T>` and `Result<T, E>`: neither can go unnoticed |
| ok, empty, don't know, broken | `enum`: a `match` has to name every case |
| A marker taken off on every way out | `Drop`: it goes by itself, on any way out |

There is no inheritance and none is missed: the caravan's rule was already "a registry, not a
hierarchy". A runner is a row or a class in `rust/crates/admin/src/domain/runner/`, in
`RunnerRegistry::new`: [adding-a-runner.md](adding-a-runner.md).

## What is forbidden, and what catches it

`scripts/check_rust_contract.py` reads these off the code, and each has a negative self-test in
`scripts/test_guards_fail.py`. The lints are in `rust/Cargo.toml`, and every crate takes them.

| Rule | Why | Caught by |
|---|---|---|
| A function lives in an `impl`; one outside needs a written reason | objects by default | guard |
| A file up to 400 lines, a function up to 60, tests aside | a 1170-line function nobody could check in parts | guard |
| No mutable state at module level | a "request running" marker that outlived its request | guard |
| One lock to a read: a guard is not asked twice in one statement, and a `let` of a guard does not outlive what it reads | a llama start that asked the cell's facts twice waited on the lock it held: its process ran, its record was never written, and every reading of the cell queued behind it (#189) | guard |
| The clock is a parameter; `rules` has no input or output | a test that was green only before three in the morning | guard |
| `unwrap_or_default`, `unwrap_or(0)` and their kin need `// absent-ok: why` | a card nobody measured, drawn as 0 % | guard |
| `unwrap`, `expect`, `panic!`, an unchecked index | a panic in place of a refusal | clippy |
| `let _ =` over a `Result` | a swallowed error | clippy |
| `unsafe` in one file, with its reason | memory errors | compiler, guard |
| A third-party package only with a written reason | code nobody watches | guard |
| TLS is named in `net` alone | one opinion on a provider's certificate | guard |
| Every public name is described | the reason stays with the code | compiler |
| A function has a caller in the program; one its tests alone need says `#[cfg(test)]` | the compiler is silent about a `pub fn` nobody calls: `minutes_of_day` was kept for its own test (#787). What was left of them stands in `UNCALLED`, and that list only shrinks | guard |
| One compiler: `rust/rust-toolchain.toml` | what CI checked is what runs | guard |
| A module of the controller's tests says which half of them it is built in | with two marks, or a mark in a form of its own, its tests are in neither half, and both halves pass without them (#759) | guard |
| A test binary runs under a time limit and ends with the run that started it | two hung tests of an abandoned `cargo test` spun a Mac for three days | runner, guard |
| A test that asks a reader again after a wait stops asking: `Patience` in `wire` | a test source that waited for ever met a loop with no end | test |
| A field of a cell's config is read by the name of a string only where it was on 2026-12-15 (`scripts/check_field_names.py`, server and page, #678) | A config was a `Map<String, Value>`: a typing error in a name is no error of the compiler, and no search by type finds who reads a field. The server now reads by `BuildFields` and `Field::NAME` (`domain/build_fields.rs`); its record is empty | guard |

## Lock order (#772)

While holding the settings document (`Store.doc`), take no other lock. While holding your own lock,
do not read the document. Take a snapshot, release the guard, then use the snapshot. If
`python3 scripts/check_lock_order.py` stops a change, trace both paths from the reported file and
line numbers. Use `--pair Store.doc PageMessages.kept` with the two reported names to see all paths.
Check whether the waits can overlap, separate the acquisitions and test the old order. Only exempt
a cycle after verifying and recording why its paths cannot meet. Remove stale exceptions after
checking that the graph still sees the relevant calls. The source scan cannot prove that a run is safe.

## Little foreign code

Plain threads and no async runtime: there are dozens of requests at a time, not thousands, a thread
does what is written, and a client's leaving is checked out loud at a point the code names. What is
left is about twenty packages, half of them for TLS, each with its reason in the guard's table:

| Package | For | Why not by hand |
|---|---|---|
| `serde_json` with `preserve_order` | the JSON of settings, journal and answers | a format with traps; a package everybody checks |
| `httparse` | HTTP headers | parsing is where attacks land |
| `libc` | a thread's processor time, local time, a file lock | the standard library does not have them |
| `rustls` with `ring` | TLS to providers, where a key goes; SHA-256 | nobody writes their own cryptography |
| `rustls-native-certs`, on macOS alone | the roots a Mac trusts, read once from its keychains' trust settings (user, admin, system) | that trust sits behind Apple's C framework; the rustls project reads it, and no `unsafe` comes into the caravan |
| `regex` | reading a cell's log, `modinfo`, package names; cutting the names of models out of an answer, for which the controller takes its accelerators (`perf`) | those rules read as expressions anyway |
| `miniz_oxide` | the controller's answers in gzip | deflate written by nobody here, in memory-safe code, with no C to build |
| `toml` | the engines' packages, `engines/<id>/engine.toml` ([engine-packages.md](engine-packages.md)) | a format a person writes, with traps of its own; read into a table, never into derived structs |

`serde` with `derive` is not taken. Settings are read as `Value` and coerced by hand: the coercion
is part of the contract (a port is taken as a number and as a string), and a field nobody knows is
not lost. An engine package is read the same way, into a `toml::Table`, and there a field nobody
knows is refused by name: a package that says more than the caravan understands must not look understood.

A build script is code too: the controller's (`crates/admin/build.rs`) finds the engines' catalog it
compiles in, and the guard reads it with the rest.

Their licences, and the licence texts the packages carry, stand in `THIRD-PARTY-NOTICES.md` at the
repository's root, which the image and every release carry beside the programs. After a change of
`rust/Cargo.lock`, `python3 scripts/third_party_notices.py` writes it again from cargo;
`scripts/check_third_party_notices.py` is red until it does ([licenses.md](licenses.md)).

## One table, and answers kept in a file

`contract/*.json` are the cases of a rule that lives in both the program and the browser: input and
expected answer. The Rust tests (`rust/crates/rules/tests/contract.rs`,
`rust/crates/admin/tests/contract.rs`) and the browser's tests read the same file, so a rule changed
on one side goes red on the other. Ugly behaviour is written down as it is and says so.

`tests/frozen/*.jsonl` keep what the programs answered on some 2,900 requests against a fake world:
models, machines and providers. `scripts/test_rust_admin_conformance.py`, `test_rust_conformance.py`
and `test_rust_scout_conformance.py` hold each program to them. An answer changed on purpose is
written again with `--write`, and the file's diff in the merge request says what changed.

`scripts/test_rust_next_row.py` holds the proxy to its own word (#754). It puts the first row of a pool
in some 40 states, with a made-up machine and made-up providers behind the real program, reads which row
the proxy names for the next request (`nextRows` in its state file), sends that request and compares who
answered it.

`scripts/test_rust_alone.py` and `scripts/test_rust_whole.py` run the real programs together: a
machine paired from the board, a model, a cell, a client's request through the entry, a new release.
Each run gives its controller an entry port of its own and a range of cell ports of its own, held
against other processes (`PortBlock` in `scripts/_ports.py`), so two sessions on one Mac may run
them at once.

`test_rust_whole.py` tells seven stories, each on a caravan of its own, and nearly all of their time is
waiting: a machine's beat, a group's minute, a report that comes late. So they are told beside each
other (`scripts/_whole_stories.py`, #759). The CI job tells three beside the main one
(`--beside 3`). A desk's Mac, which other desks load, tells one by default, as before. Five of the
stories wait until the main one has a machine, a model and a running cell: without those none of them
can pass, and the main one's own words say what is broken. A story that never began counts as not
passed, whatever the main one came to. The log keeps the order of the stories, and the ends of the
programs' logs stand with the story that failed.

One of the seven is of a model that hangs (`scripts/_whole_hung_model.py`, #781). Its scout may hold 100
files. Four askers ask that model again and again and leave, and the board's page is open. The model
beside it must answer all the while, and the board's Stop must stop the one that hangs. Then silent
connections take every file, and the scout says so once and spends no processor on it.

A comparison sees only what it was asked. So a rule that can lose data has a permanent test beside
its code, and every such test has been seen to go red on a broken copy of the rule.

## A test that hangs is red, not quiet

On 2026-11-04 a source of bytes in the tests of `wire` waited for ever after its last piece, and the
test asked again at once after every wait. libtest only warned after 60 seconds, cargo has no time
limit, and the agent that had started `cargo test` in the background left it: the binary spun two
cores of a Mac for three days. Two things stand against that now:

- The readers of `wire` are tested against one source, `wire/src/stutter.rs`: `Stutter` waits
  before every read, keeps the rest of a long piece for the next read and ends after its last piece,
  and `Patience` asks a reader again after a wait but fails the test after 10,000 waits in a row.
- cargo starts every test binary through `scripts/rust_test_runner.py` (the root
  `.cargo/config.toml`): 300 seconds, then the binary and everything it started are stopped and the
  run fails with exit 124 and a line naming it. The same happens when the run that started it is gone
  — cargo killed, or the runner itself killed outright. `docs/operations.md` has the details.
