#!/usr/bin/env bash
# Prepare the public mirror. Does everything except send it.
#
# The steps are here, in order, with the refusals first. The public copy has one
# remote, GitHub, and never the private repository. The last step is not a push:
# it prints the command and stops, for sending is a person's decision. A tag
# goes by its name, never all of them at once.
#
#   scripts/sync-public.sh --dry-run    everything, and the commits are not left in the public copy
#   scripts/sync-public.sh              prepare the commits, one for each merged change, print the push command
#   scripts/sync-public.sh --scan DIR   the two leak scans and the pictures only, over DIR: the checks a sync
#                                       makes of the files, with nothing else — what scripts/test_public_leaks_agree.py
#                                       and scripts/test_public_pictures.py ask for, so the tests meet the steps
#                                       this script really takes (issues #236, #539)
#   scripts/sync-public.sh --public-checks DIR
#                                       the files a sync carries, put in DIR (empty), and the guards and tests the release
#                                       runs on the public copy, run there; nothing written outside DIR, nothing sent. What
#                                       scripts/test_public_copy_guards.py asks in CI's `checks` job (issue #657)
#
# The mirror receives RELEASES only: a version bump with its CHANGELOG section
# and a tag pushed by name. Housekeeping — a script comment, a CI tweak, a
# journal line — waits for the next release; four such commits in one day on
# the public history were asked never to happen again (2026-09-05).
#
set -euo pipefail

PRIV="${CARAVAN_PRIVATE:-$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)}"
# The public copy stands next to this repository, under the same project folder
# (Project/caravan/lama-caravan/lama-caravan-github since 2026-10-04): found from
# here, so a move of the folder does not leave the script pointing at the old place.
PUB="${CARAVAN_PUBLIC:-$(cd "$PRIV/.." && pwd)/lama-caravan-github}"
# Or under the folder above it, by the project's own name.
[[ -n "${CARAVAN_PUBLIC:-}" || -d "$PUB/.git" ]] || PUB="$(cd "$PRIV/../.." && pwd)/lama-caravan"
PUBLIC_REMOTE="${CARAVAN_PUBLIC_REMOTE:-git@github.com:thepr0metheus/lama-caravan.git}"
IDENT_NAME="thepr0metheus"
IDENT_MAIL="thepr0metheus@users.noreply.github.com"

DRY=0
[[ "${1:-}" == "--dry-run" ]] && DRY=1
# Any other word is refused: until issue #657 a word this script did not know started a real run.
case "${1:-}" in ""|--dry-run|--scan|--public-checks) ;; *) printf 'ОТКАЗ: неизвестный ключ: %s\n' "$1" >&2; exit 1 ;; esac

# Never mirrored. Not a scrub list — these files simply do not belong to the
# public project.
# tests/golden/ is a photograph of THIS fleet: 25 real cells, their model paths,
# their hand-written commands. Useful here, meaningless publicly, and it carries
# operator names by construction — a scrub would have to rewrite the very thing
# the snapshot exists to preserve. So it stays private, and the public CI does
# not run test_golden (it never did).
# .github/workflows/ci.yml IS mirrored — check_ci_coverage reads it, and the
# self-test runs that guard on the public tree too. But the workflow is this
# fleet's own gate (guards and snapshots written against the operator's tree),
# and on GitHub it could only fail and notify. So the file ships and the runs
# are switched off there:  gh workflow disable ci --repo <public>  (2026-09-05);
# `gh workflow enable ci` brings them back.
# docs/oop-rewrite.md and docs/clients-page.md are working journals — session
# notes in the operator's voice, not documentation of the project. Asked to stay
# private on 2026-09-05; the public reference for modules is docs/frontend.md.
# docs/scout-split.md and docs/foreign-engines.md are working plans of the
# same kind (2026-09-24, 2026-09-25).
# docs/rust-rewrite.md and docs/tests-that-left.md are the working journals of the
# move to Rust, of the same kind (2026-11-02); the public reference is docs/rust-code.md.
# docs/business-requirements-caravan-scout.md is a draft for the owner to agree,
# meant for the home wiki, not for the public project (2026-10-05). It ships
# only when the owner says so.
# docs/cell-workspace-plan.md, docs/engine-catalog-plan.md, docs/next-fixes-2026-11-11.md,
# docs/basalt-security-2026-11-11.md, docs/voice-acceptance.md, docs/model-defaults-audit.md
# and docs/superpowers/ are working plans of the same kind; the owner asked for them
# to stay private on 2026-12-06 (epic #533, issue #534).
# docs/mockups/ and the frames of docs/screenshots/ whose names start with 499-, 504-,
# on-demand- or 722- are mock-ups and acceptance frames in Russian; three of the 504-
# frames photograph the live board, a machine of this fleet and its address on it. They
# stay private by the owner's word of 2026-12-06. The 722- frames (#722, 2026-12-18) draw
# a block of /engines in a browser from written-out answers: no machine of the fleet is on
# them, but no public file shows them either, and a picture no file of the copy shows stays
# out (scripts/check_public_pictures.py, issue #539). The screenshots README.md shows go out
# as before: scripts/test_public_mirror_files.py holds both sides, file by file.
# favicon.png is the project's icon in the owner's Orca sidebar (2026-11-29): Orca reads it by
# its place in the root, and no file of the copy shows it, a changelog line alone names it. A
# picture that no file of the copy shows stays out (scripts/check_public_pictures.py, issue #539);
# the public copy never had this one.
# PROGRESS-<issue>.md, at any depth, is a desk's notes on the steps of an issue: it lives in the branch and
# leaves before the merge. PROGRESS-651.md was merged and stood in the set of 2.2.0 (issue #658).
# docs/progress/ holds the course of an issue's work, in Russian (docs/progress/params-page-649.md, #649): it stays in
# the private tree and out of the copy, the folder whole (issue #658).
# scripts/private-words.txt is PRIVATE_LIST below: the words the copy must not carry cannot go out in it.
EXCLUDE_RE='^(AGENTS\.md|docs/related-projects\.md|docs/oop-rewrite\.md|docs/clients-page\.md|docs/scout-split\.md|docs/foreign-engines\.md|docs/cell-keys\.md|docs/business-requirements-caravan-scout\.md|docs/rust-rewrite\.md|docs/tests-that-left\.md|docs/launch-settings\.md|docs/cell-workspace-plan\.md|docs/engine-catalog-plan\.md|docs/next-fixes-2026-11-11\.md|docs/basalt-security-2026-11-11\.md|docs/voice-acceptance\.md|docs/model-defaults-audit\.md|docs/superpowers/|docs/mockups/|docs/progress/|docs/public-records/|docs/screenshots/(499|504|on-demand|722)-|favicon\.png|scripts/refactor/|tests/golden/|deploy/nas/|scripts/private-words\.txt|(.*/)?PROGRESS-[^/]*\.md$)'

# Anything matching this in the public tree stops the sync. Machine names and
# addresses are the operator's, not the project's; "Revoice" is a private
# project's name; capital "Skynet" is prose. In small letters the name is the
# controller's old id in stored data as well, so FLEET_RE below stops it and
# FLEET_ALLOW lets the ids through (issue #540). The prose names in Russian, in
# any case and inside a word, the machines' own hostnames and the home network's
# domain are the operator's too: one reached a CHANGELOG entry and one a
# fixture, and the scan saw neither (2026-10-07). So is a private key, by the
# first line of its PEM, of any kind (RSA, EC, OPENSSH, ENCRYPTED): a ready key
# of a TLS test lay in the copy's files from 2026-11-15 until !1101, and the scan
# passed it (issue #657).
LEAK_RE='192\.168|/home/skynet|/home/foreman|/Users/mac|[Rr]evoice|@gmail|Skynet|forgejo|[Сс][Кк][Аа][Йй][Нн][Ее][Тт]|skynet-pc|foreman-pc|lan\.home\.arpa|-----BEGIN [A-Z ]*PRIVATE KEY-----'
# One way past LEAK_RE: a crate author's copyright line in THIRD-PARTY-NOTICES.md, which carries the licence texts the crates
# ship as they ship them (scripts/third_party_notices.py) — an address there is the author's own, public on crates.io, and
# the licence asks for the line whole. Only a whole line `Copyright (c) … <address@gmail.com>` of that one file passes.
#
# LEAK_RE, LEAK_ALLOW, FLEET_RE and FLEET_ALLOW are one rule read by two readers: `scan` below runs them through grep -E, and
# scripts/check_public_leaks.py — which reads these very lines out of this file, so the strings live once — reads them as
# Python's `re`. Both readers are now told to take extended expressions. Until issue #236 was fixed (2026-11-23) the exemption
# here was filtered with plain grep, that is a basic expression, where `|` is an ordinary character: FLEET_ALLOW let nothing
# past the sync, so a line carrying the benchmark name "swe-atlas" stopped the mirror while the guard passed it. What the two
# readers still do apart is named in scripts/test_public_leaks_agree.py, which asks both about the same lines.
LEAK_ALLOW='^THIRD-PARTY-NOTICES[.]md:[0-9][0-9]*:Copyright [(][Cc][)][^<]*<[A-Za-z0-9._%+-][A-Za-z0-9._%+-]*@gmail[.]com>$'
FLEET_RE='\b(cerberus|mason|mimir|foreman|crab|tyche|hephaestus|themis|talos|atlas)\b|[Ss][Kk][Yy][Nn][Ee][Tt]'
# Turkish "atlasın" ("to skip") is a word, not a machine; "swe-atlas" is the public benchmark
# SWE-Atlas-QnA-AA's own dataset name (Artificial Analysis), not a machine either.
# The GPU machine's name is stopped in any case and inside a word, with no word boundary: a constant, a variable before an
# underscore and a hostname with a suffix carried it as well as prose did (issue #540). The Mac mini's name is stopped so too,
# by PRIVATE_LIST below: the copy cannot carry it even as a pattern (issue #658).
# "skynet" in small letters is the GPU machine in prose, and the controller's old id in what older controllers stored.
# The code still reads the ids, so they pass and the prose does not: the proxy id namespace `skynet:proxy:<port>`
# (scripts/check_proxy_id_namespace.py), the old server id `skynet:llama-server:<port>`, and the old host id as the string
# the code compares, "skynet" — between spaces in the test of its trim, in capitals in the test that refuses it in any
# case, escaped in a Python string of JavaScript in another. A page that names the id writes it the same way, and a
# quote cannot tell such a page from prose that quotes the name: that is where this rule stops seeing. An exemption frees
# the words it matches, not the line they stand in (`scan` below): a machine's name beside an id still stops.
FLEET_ALLOW='atlasın|swe-atlas|skynet:(proxy|llama-server):|"skynet"|" skynet "|" SKYNET "|\\"skynet\\"'

# The words the copy must not carry and must not name either: the agents' names and their machine's (issue #658, the owner's
# word of 2026-12-17: «Сначала убрать имена»), and other words of the home (#789). Not written here: this script goes to the
# copy, so the list is a file of the private tree that EXCLUDE_RE keeps out. Its `rule:` lines are joined into one expression
# and read without regard to case, `grep -iE` here and `re.I` in scripts/check_public_leaks.py, over every file a sync carries
# and this script too. A release without the list refuses: it would carry the names unchecked. `--scan` without it, in the
# public copy, says so and goes on.
PRIVATE_LIST='scripts/private-words.txt'

say()  { printf '  %s\n' "$*"; }
head1() { printf '\n== %s\n' "$*"; }
die()  { printf '\nОТКАЗ: %s\n' "$*" >&2; exit 1; }

# One scan, both times it is run: a folder's files, a rule, and the one way past it. Extended expressions on both
# ends, `grep -E` and `sed -E` — the rule and its exemption are read the same way, and the same way
# scripts/check_public_leaks.py reads them. LC_ALL is pinned for the greps: FLEET_RE uses `\b`, and in a C locale
# grep reads the file byte by byte, so `\batlas\b` reaches into a Turkish word ("atlasın") and stops the sync on a
# line the guard passes — a UTF-8 locale is the only one where the two readers see the same words (issue #236).
#
# The exemption frees the words it matches, not the line they stand in (issue #540): sed cuts each of them out of the
# line as grep printed it, a space in its place, and the rule reads what is left. Until then the exemption dropped the
# whole line, so an allowed id let a machine's name beside it out too. sed reads byte by byte, in the C locale: an
# exemption is spelled letter by letter, and BSD sed refuses a byte that is not UTF-8 in a UTF-8 locale. A cut or a
# reading that fails stops the sync: a sed or a grep that printed nothing would pass every line. So does a file the greps
# could not read. Until #789 their errors were thrown away: a file in the root whose name begins with a hyphen was a key to
# grep, which then read no file at all, and the scan said «clean».
scan() {   # scan <folder> <list of files> <regex> <allow-regex-or-empty> <message> [-i]
    local root="$1" list="$2" hits cut=$'\001'
    # -H even for one file: hits print as `path:number:line`, which is what an exemption anchored to a path (LEAK_ALLOW) and
    # scripts/check_public_leaks.py both read; without it a one-file list printed no path, and the exemption could not match.
    # grep ends with 1 when it found nothing, and with more when it could not read.
    hits="$(cd "$root" && tr '\n' '\0' < "$list" \
        | xargs -0 env LC_ALL=C.UTF-8 sh -c 'grep "$@"; [ $? -le 1 ] || exit 255' - ${6:+"$6"} -IHnE -e "$3" --)" \
        || die "скан прочитал не все файлы (см. выше)"
    if [[ -n "$4" && -n "$hits" ]]; then
        hits="$(printf '%s\n' "$hits" | env LC_ALL=C sed -E "s${cut}$4${cut} ${cut}g")" || die "исключение не прочитано: $4"
        hits="$(printf '%s\n' "$hits" | env LC_ALL=C.UTF-8 grep -E "$3")" || [[ $? -eq 1 ]] || die "правило не прочитано: $3"
    fi
    # Anything but blanks, asked of grep: bash 3.2 strips the blanks of a long string in quadratic time, and the
    # private words found in 185 lines of the copy of 2.2.0 held the scan for minutes (issue #658).
    if printf '%s\n' "$hits" | grep '[^[:space:]]' >/dev/null; then
        printf '%s\n' "$hits" | head -20 | sed 's|^|       |'
        die "$5"
    fi
}

# The private list's rules as one expression, nothing where the list is not. What the list's absence means is the caller's.
private_rule() {
    [[ -f "$PRIV/$PRIVATE_LIST" ]] || return 0
    sed -n 's/^rule: //p' "$PRIV/$PRIVATE_LIST" | paste -sd'|' -
}

# The private words over a folder: the files of the list, and this script, which holds no such word and is scanned for one.
private_scan() {   # private_scan <folder> <list of files> <rule>
    scan "$1" <(cat "$2"; [[ -f "$1/scripts/sync-public.sh" ]] && echo scripts/sync-public.sh) "$3" "" \
        "имена агентов или их машины, другие домашние слова (список $PRIVATE_LIST): напишите роль — «the review's finding 5 on !1149», «the coordinator»" -i
}

# Keys and tokens in a folder the sync carries (issue #791). Asked before the scans: they print the line they stop, and a key is not to be
# printed. The one list of the kinds and its one reader are in scripts/check_public_leaks.py, which says the kind, the file and the line.
keys() {   # keys <folder>
    python3 "$PRIV/scripts/check_public_leaks.py" --keys "$1" || die "в файлах есть ключ или токен (см. выше)"
}

# A picture goes to the copy only when a file that goes there too shows it. The scans above read text and skip a picture:
# nineteen frames came into the tree with no file showing them, three of them photographs of the live board with a machine's
# name and its address on them (issue #539). scripts/check_public_pictures.py is the rule's one reader: this asks it about a
# folder, and its no stops the sync.
pictures() {   # pictures <folder>
    python3 "$PRIV/scripts/check_public_pictures.py" "$1" || die "проверка картинок не прошла (см. выше)"
}

# The words on the pictures the sync would carry: the rule of the text, and no Russian line (issue #657). The scans above cannot
# read a picture; three photographs of the live board carried a machine's name and a home address, nineteen frames were in
# Russian (2026-12-06). scripts/public_picture_text.py reads them with macOS Vision and stops on a picture it could not read, and
# on a machine with no reader at all: not read is not clean. Not in `--scan`: that mode runs on CI's Linux too, where no picture
# can be read; scripts/test_public_picture_text.py reads this function's place in the run instead.
picture_text() {   # picture_text <folder>
    python3 "$PRIV/scripts/public_picture_text.py" "$1" || die "текст на картинках не проверен или не прошёл (см. выше)"
}

# The two scans and the pictures, over a folder the caller points at: what scripts/test_public_leaks_agree.py and
# scripts/test_public_pictures.py ask, so they test the steps this script takes and not a copy of them. The files are
# chosen as a sync chooses them — EXCLUDE_RE applied, this script its own exemption, and the folders
# scripts/check_public_leaks.py leaves out in a copy without git — as far as a walk of a folder knows them: it has no
# .gitignore, and which files each reader reaches is not what those tests ask.
scan_only() {   # scan_only <folder>
    local root="${1:-}"
    [[ -n "$root" && -d "$root" ]] || die "--scan: папки нет: ${root:-<не указана>}"
    # Global on purpose: the EXIT trap of a script runs after this function is gone, and a `local` name would be unbound there.
    SCAN="$(mktemp)"; trap 'rm -f "$SCAN"' EXIT
    ( cd "$root" && find . \( -name .git -o -name __pycache__ -o -name node_modules -o -name var -o -name logs \) -prune -o -type f -print ) \
        | sed 's|^\./||' | grep -vE "$EXCLUDE_RE" | grep -v '^scripts/sync-public\.sh$' > "$SCAN" || true
    say "под сканом: $(wc -l < "$SCAN" | tr -d ' ') файлов"
    keys "$root"
    scan "$root" "$SCAN" "$LEAK_RE" "$LEAK_ALLOW" "найдены запретные строки (см. выше)"
    scan "$root" "$SCAN" "$FLEET_RE" "$FLEET_ALLOW" "имена машин флота (чинить в ПРИВАТЕ — иначе rsync вернёт)"
    local words; words="$(private_rule)"
    if [[ -n "$words" ]]; then private_scan "$root" "$SCAN" "$words"; else say "частного списка $PRIVATE_LIST нет: имена агентов не проверены"; fi
    pictures "$root"
    say "чисто"
}

# git's list of names, one on a line, as they are. Without -z git writes a name with a Russian letter in quotes and by the numbers of its
# bytes: EXCLUDE_RE does not know the name so, `rm` does not find it, and no scan can open it (#789).
names() {   # names <tree> [<words for git ls-files>]
    git -C "$1" ls-files -z "${@:2}" | tr '\0' '\n'
}

# The files a sync carries from a tree: git's list minus EXCLUDE_RE. One line for the release and for `--public-checks`. Sorted byte by
# byte, as `comm` below compares: in some locales of macOS two Russian names of one length are one name to it.
carried() {   # carried <tree>
    names "$1" | grep -vE "$EXCLUDE_RE" | LC_ALL=C sort
}

# The guards and tests the release runs on the public copy, over a folder that holds it. One list for the release and for
# `--public-checks`, which CI asks through scripts/test_public_copy_guards.py (issue #657): a guard that leans on a file EXCLUDE_RE
# keeps private passed CI and failed here, on the day of the release. A failing check prints what it said; test_guards_fail's
# last line is printed after its mark, for it counts the skips and names their reasons. No glob of scripts/test_*.py here: a
# test that asks for this function would start itself.
public_checks() {   # public_checks <folder>
  ( cd "$1"
    python3 -m py_compile $(git ls-files '*.py') && echo "  py_compile ✓" || exit 1
    for g in check_messages_i18n check_i18n_calls check_tour_i18n check_boot_guard \
             check_field_homes check_runner_model_fields check_command_mirrors check_cell_python_floor check_cell_self_capture check_proxy_id_namespace \
             check_cell_health_contract; do
        printf '  %-30s ' "$g"
        [[ -f "scripts/$g.py" ]] || { echo "✗ такого файла нет — список в sync-public.sh устарел"; exit 1; }
        out="$(python3 "scripts/$g.py" 2>&1)" && echo "✓" || { echo "✗"; printf '%s\n' "$out" | tail -40; exit 1; }
    done
    printf '  %-30s ' "testability_names"
    out="$(python3 scripts/testability_names.py --check 2>&1)" && echo "✓" || { echo "✗"; printf '%s\n' "$out" | tail -40; exit 1; }
    # A listed file that is gone is said as such: a bare ✗ read as a failing
    # test when test_slot_artifacts had left with its code (step 6.9).
    for t in test_guards_fail test_cell_servers; do
        printf '  %-30s ' "$t"
        [[ -f "scripts/$t.py" ]] || { echo "✗ такого файла нет — список в sync-public.sh устарел"; exit 1; }
        out="$(python3 "scripts/$t.py" 2>&1)" && echo "✓ $(printf '%s\n' "$out" | tail -n 1)" \
            || { echo "✗"; printf '%s\n' "$out" | grep -vE '^  ok ' | tail -60; exit 1; }
    done
  )
}

# `--public-checks DIR`: the copy as a sync would carry it, in a folder the caller made empty, and the release's checks on it.
# It writes into DIR alone: tar out of this tree, git's own files in DIR. The public copy is never looked at.
public_checks_only() {   # public_checks_only <folder>
    local dir="${1:-}"
    [[ -n "$dir" && -d "$dir" ]] || die "$MODE_WORD: папки нет: ${dir:-<не указана>}"
    [[ -z "$(ls -A "$dir")" ]] || die "$MODE_WORD: папка не пуста: $dir"
    [[ -d "$PRIV/.git" || -f "$PRIV/.git" ]] || die "$MODE_WORD: у $PRIV нет git — список файлов копии взять неоткуда"
    carried "$PRIV" | tar -C "$PRIV" -cf - -T - | tar -C "$dir" -xf - || die "$MODE_WORD: файлы копии не перенесены в $dir"
    say "набор копии: $(carried "$PRIV" | wc -l | tr -d ' ') файлов"
    git -C "$dir" init -q && git -C "$dir" add -A || die "$MODE_WORD: git в $dir не сработал"
    public_checks "$dir" || die "проверки на публичном дереве не прошли"
}

if [[ "${1:-}" == "--scan" ]]; then
    scan_only "${2:-}"
    exit 0
fi
MODE_WORD="--public-checks"
if [[ "${1:-}" == "$MODE_WORD" ]]; then
    public_checks_only "${2:-}"
    exit 0
fi

head1 "проверки перед началом"
[[ -d "$PRIV/.git" ]] || die "приватного репозитория нет: $PRIV"
# Before the public copy is looked at: a release without the list would carry the agents' names unchecked (issue #658).
WORDS="$(private_rule)"
[[ -n "$WORDS" ]] || die "частного списка слов нет или в нём нет правил: $PRIV/$PRIVATE_LIST — без него имена агентов и их машины не проверены, выгрузка не идёт"
say "частный список слов: $(sed -n 's/^rule: //p' "$PRIV/$PRIVATE_LIST" | wc -l | tr -d ' ') правил"
[[ -d "$PUB/.git" ]]  || die "публичной копии нет: $PUB"
# One run at a time: two would write into one copy (issue #791). macOS has no `flock` command, so Python takes the lock, and descriptor 9
# holds it until this script ends, however it ends. The `git fetch` lines below close 9: git may leave a tidy-up running behind it.
exec 9>"$PUB/.git/caravan-sync.lock"
python3 -c 'import fcntl; fcntl.flock(9, fcntl.LOCK_EX | fcntl.LOCK_NB)' 2>/dev/null || die "другая выгрузка в $PUB ещё идёт: дождитесь её конца"

# 1. One remote. A public copy that can see the private repository is one fetch
#    away from carrying its history.
# Plain read loop, not mapfile: macOS ships bash 3.2 and this must run on the
# laptop that does the syncing as well as on Linux.
while IFS= read -r r; do
    [[ -z "$r" ]] && continue
    url="$(git -C "$PUB" remote get-url "$r")"
    if [[ "$url" != "$PUBLIC_REMOTE" ]]; then
        die "в публичной копии посторонний remote: $r → $url
       У копии один remote: из другого сюда придёт приватная история.
       Удалите его: git -C $PUB remote remove $r"
    fi
done < <(git -C "$PUB" remote)
say "remote только один и правильный: $PUBLIC_REMOTE"

# 2. Mirroring an uncommitted tree publishes work the private history does not
#    have, which cannot then be traced back to a commit. Untracked files count
#    whatever git's settings say (status.showUntrackedFiles=no hides them): the
#    pictures step below reads the untracked files too, and only in a clean tree
#    are the files it reads the files the sync carries.
[[ -z "$(git -C "$PRIV" status --porcelain --untracked-files=normal)" ]] \
    || die "в приватном дереве есть незакоммиченные изменения — сначала коммит"
say "приватное дерево чистое: $(git -C "$PRIV" log -1 --format='%h %s' | cut -c1-60)"

git -C "$PUB" fetch -q origin 9>&-
say "origin/main: $(git -C "$PUB" log -1 --format='%h %s' origin/main | cut -c1-60)"

# 3. Releases only, as the header says: the number is the code's, GitHub has no tag of it yet, and the changelog has its section. A dry run
#    goes on and says it: that is how a tree is looked at before its number is raised (#711). The tag is asked of GitHub, not of the copy:
#    a fetch does not bring a tag that stands outside GitHub's branches, and a tag of a release made and not sent stays in the copy (#789).
VERSION_NOW="$(sed -n 's/^pub const VERSION: &str = "\(.*\)";$/\1/p' "$PRIV/rust/crates/admin/src/lib.rs")"
[[ -n "$VERSION_NOW" ]] || die "версия не прочитана из rust/crates/admin/src/lib.rs"
NOT_YET="" ASKED=0
git -C "$PUB" ls-remote -q --exit-code --tags origin "refs/tags/v$VERSION_NOW" >/dev/null || ASKED=$?
case $ASKED in
    0) NOT_YET="версия $VERSION_NOW уже вышла: на GitHub есть тег v$VERSION_NOW" ;;
    2) ;;  # git's own word for «no such tag»
    *) die "GitHub не ответил, есть ли на нём тег v$VERSION_NOW: git ls-remote, код $ASKED" ;;
esac
grep -qF "## $VERSION_NOW — " "$PRIV/CHANGELOG.md" || NOT_YET="${NOT_YET:-в CHANGELOG.md нет раздела версии $VERSION_NOW}"
[[ -z "$NOT_YET" || $DRY -eq 1 ]] || die "$NOT_YET. В копию уходят только выпуски: поднимите номер в rust/crates/admin/src/lib.rs и соберите раздел,
       python3 scripts/changelog.py release <номер>"
say "версия: $VERSION_NOW${NOT_YET:+ — ВНИМАНИЕ, настоящий прогон откажет: $NOT_YET}"

head1 "картинки"
# Asked of the private tree, before a file is carried. The tree is clean (step 2), so the files the guard reads there are the
# files the sync carries: the committed files minus EXCLUDE_RE. A picture none of them shows stops the sync with nothing copied.
# scripts/test_public_pictures.py reads this line's place: a test cannot start the run itself.
pictures "$PRIV"

head1 "текст на картинках"
# The same tree and the same files as the step above, before a file is carried: scripts/test_public_picture_text.py reads this
# line's place.
picture_text "$PRIV"

head1 "перенос файлов"
LIST="$(mktemp)"; trap 'rm -f "$LIST"' EXIT
carried "$PRIV" > "$LIST"
say "к переносу: $(wc -l < "$LIST" | tr -d ' ') файлов"

BRANCH="sync-$(git -C "$PRIV" show -s --format=%h HEAD)"
git -C "$PUB" checkout -q -B "$BRANCH" origin/main
rsync -a --files-from="$LIST" "$PRIV"/ "$PUB"/

# A file that left the private list is still present publicly until removed —
# tracked OR not. The untracked half matters: a run that rsynced a file and then
# died in the leak scan leaves it on disk, where the next run's scan finds it
# again and the transfer list no longer explains why it is there. Ignored files
# (the public copy's own var/) are outside this by construction: they can never
# be committed, and sweeping them would delete someone's working state.
gone=0
while IFS= read -r f; do
    [[ -z "$f" ]] && continue
    git -C "$PUB" rm -q --cached --ignore-unmatch -- "$f" >/dev/null
    rm -f "$PUB/$f"
    say "убран из публичного: $f"
    gone=$((gone + 1))
done < <(LC_ALL=C comm -13 "$LIST" <(names "$PUB" -c -o --exclude-standard | LC_ALL=C sort -u))
[[ $gone -eq 0 ]] && say "лишних файлов нет"

head1 "лик-скан"
# Everything `git add -A` could stage: tracked files AND untracked ones that are
# not ignored. Not the whole directory — the public copy accumulates local junk
# under an ignored var/, which cannot be committed and only buries the real
# findings. Not the diff either: "Revoice" lived in the public copy from the
# very first sync, and a diff-only scan never looked at it again.
#
# This script is the one exemption: the forbidden strings are its search
# patterns. The limit is real — a leak written INTO this file would not be
# caught here — and it is the file most likely to be read before it is changed.
SCAN="$(mktemp)"; trap 'rm -f "$LIST" "$SCAN"' EXIT
names "$PUB" -c -o --exclude-standard | grep -v '^scripts/sync-public\.sh$' > "$SCAN"
say "под сканом: $(wc -l < "$SCAN" | tr -d ' ') файлов (отслеживаемые + неигнорируемые)"

keys "$PUB"
# One scan, the same for the sync and for `--scan` above: the rule and its exemption through `grep -E`.
scan "$PUB" "$SCAN" "$LEAK_RE" "$LEAK_ALLOW" "найдены запретные строки (см. выше)"
scan "$PUB" "$SCAN" "$FLEET_RE" "$FLEET_ALLOW" "имена машин флота (чинить в ПРИВАТЕ — иначе rsync вернёт)"
private_scan "$PUB" "$SCAN" "$WORDS"
say "чисто"

head1 "гварды и тесты на публичном дереве"
public_checks "$PUB" || die "проверки на публичном дереве не прошли"

head1 "записи"
# add -A, never `commit -am`: -am stages only files git already tracks, so a NEW
# module is silently left behind. That happened once — the public CI went red on
# an import of a file that had never been committed.
git -C "$PUB" add -A
if git -C "$PUB" diff --cached --quiet; then
    say "нечего синхронизировать — публичная копия уже совпадает"
    exit 0
fi
# Every change merged into the private main since the last release is a commit of its own on GitHub, with English words of what changed and
# why (issue #791). scripts/public_records.py makes them out of the private main's own commits, in a folder of their own, and says why when it
# cannot. The files staged above came here another way, and it is they that went through the checks: the last commit must hold them exactly,
# or something unchecked would be sent.
RECORDS="$(mktemp -d)"; trap 'rm -rf "$LIST" "$SCAN" "$RECORDS"' EXIT
python3 "$PRIV/scripts/public_records.py" "$PUB" "$RECORDS" || die "записи не собраны (см. выше)"
git -C "$PUB" fetch -q --no-tags "$RECORDS" main 9>&-
if ! git -C "$PUB" diff --cached --quiet FETCH_HEAD; then
    git -C "$PUB" diff --cached --name-status FETCH_HEAD | head -20 | sed 's|^|       |'
    die "код последней записи не равен проверенному набору: чем они отличаются, см. выше"
fi
say "код последней записи равен проверенному набору"

if [[ $DRY -eq 1 ]]; then
    head1 "сухой прогон"
    say "изменений: $(git -C "$PUB" diff --cached --stat | tail -1)"
    git -C "$PUB" reset -q
    git -C "$PUB" checkout -q -- . 2>/dev/null || true
    say "записи в копию НЕ положены, ветка $BRANCH оставлена"
    exit 0
fi
git -C "$PUB" reset -q --soft FETCH_HEAD
say "последняя запись: $(git -C "$PUB" log -1 --format='%h %s')"
say "файлов: $(git -C "$PUB" diff --stat origin/main HEAD | tail -1)"

head1 "отправка — вручную"
cat <<EOF
  Скрипт НЕ пушит: отправляет человек.
  Прочитайте записи, затем отправьте ветку по имени:

      git -C "$PUB" log --reverse origin/main..$BRANCH
      git -C "$PUB" push origin $BRANCH:main

  Тег ставят на последнюю запись, от имени издателя, и тоже отправляют по имени. Никогда --tags.

      GIT_COMMITTER_NAME="$IDENT_NAME" GIT_COMMITTER_EMAIL="$IDENT_MAIL" git -C "$PUB" tag -a -f v$VERSION_NOW -m $VERSION_NOW $BRANCH
      git -C "$PUB" push origin v$VERSION_NOW

  После пуша сверить, что на той стороне ровно то, что ожидалось:

      git -C "$PUB" ls-remote --heads origin
EOF
