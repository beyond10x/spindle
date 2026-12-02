#!/bin/sh
# Adversarial cases for scripts/changed-paths.sh and scripts/within.sh (story:planning-only-prs-skip-tests,
# story:test-step-within-budget). POSIX sh; run as `sh scripts/gate-scripts.adversary-test.sh`.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
paths=${CHANGED_PATHS:-$root/scripts/changed-paths.sh}
within=${WITHIN:-$root/scripts/within.sh}
work=$root/target/gate-scripts-adversary
rm -rf "$work"
mkdir -p "$work"

failures=0
cases=0

fail() {
    echo "gate-scripts-adversary: FAIL: $*" >&2
    failures=$((failures + 1))
}

git_() {
    git -c user.name=test -c user.email=test@invalid -c init.defaultBranch=main "$@"
}

# A repository whose base holds a design document a test reads and one source file.
base_repo() {
    repo=$work/repo
    rm -rf "$repo"
    mkdir -p "$repo/docs/design" "$repo/crates/a/src"
    (
        cd "$repo"
        git_ init -q
        i=0
        while [ "$i" -lt 40 ]; do
            echo "line $i of the design document a test reads" >>docs/design/spindle.md
            echo "pub fn f$i() -> u32 { $i }" >>crates/a/src/lib.rs
            i=$((i + 1))
        done
        git_ add -A
        git_ commit -q -m base
        git_ checkout -q -b change
    )
}

# Commits what the change branch holds and merges it into main as GitHub's merge commit does.
merge_change() {
    (
        cd "$repo"
        git_ add -A
        git_ commit -q --allow-empty -m change
        git_ checkout -q main
        git_ merge -q --no-ff -m merge change
    )
}

github_class() {
    event=$1
    : >"$work/output"
    (cd "$repo" && GITHUB_EVENT_NAME=$event GITHUB_OUTPUT=$work/output sh "$paths" github) >/dev/null
    sed -n 's/^class=//p' "$work/output"
}

expect_github() {
    want=$1
    what=$2
    got=$(github_class "${3:-pull_request}")
    cases=$((cases + 1))
    [ "$got" = "$want" ] || fail "github: $what is '$got', want $want"
}

expect_classify() {
    want=$1
    shift
    got=$(printf '%s\n' "$@" | sh "$paths" classify)
    cases=$((cases + 1))
    [ "$got" = "$want" ] || fail "classify [$*] is '$got', want $want"
}

expect_within() {
    want=$1
    what=$2
    shift 2
    status=0
    sh "$within" "$@" >"$work/within.out" 2>"$work/within.err" || status=$?
    cases=$((cases + 1))
    [ "$status" -eq "$want" ] || fail "within $what exits $status, want $want: $(cat "$work/within.err")"
}

# --- changed-paths.sh github: what git diff --name-only reports for a rename or a delete -------

# Moving the design document rally.rs and adversary_rally.rs read breaks those tests: code.
base_repo
(cd "$repo" && mkdir -p docs/archive && git mv docs/design/spindle.md docs/archive/spindle.md)
merge_change
expect_github code "a rename of docs/design/spindle.md to docs/archive/spindle.md"

# Moving a source file out of crates/ into .engineering/ removes it from the build: code.
base_repo
(cd "$repo" && mkdir -p .engineering/attic && git mv crates/a/src/lib.rs .engineering/attic/lib.rs)
merge_change
expect_github code "a rename of crates/a/src/lib.rs into .engineering/attic/"

# Deleting the design document a test reads: code.
base_repo
(cd "$repo" && git rm -q docs/design/spindle.md)
merge_change
expect_github code "a delete of docs/design/spindle.md"

# A planning file whose name holds a space, alone: planning.
base_repo
(cd "$repo" && mkdir -p .engineering/planning && echo x >".engineering/planning/a b.md")
merge_change
expect_github planning "one .engineering/ file with a space in its name"

# A merge commit that changes nothing: code, never a skip on no evidence.
base_repo
merge_change
expect_github code "a merge commit with no changed path"

# A pull_request checkout that is not a merge commit: code.
base_repo
(cd "$repo" && echo x >README.md && git_ add -A && git_ commit -q -m one)
expect_github code "a pull_request HEAD with one parent"

# Any event but pull_request: code.
base_repo
(cd "$repo" && mkdir -p .engineering && echo x >.engineering/a.md)
merge_change
expect_github code "a merge_group event with a planning-only change" merge_group

# --- changed-paths.sh classify: odd path shapes ------------------------------------------------

expect_classify code -- crates/a/src/lib.rs
expect_classify code '-n' crates/a/src/lib.rs
expect_classify planning '-n.md'
expect_classify code 'crates/a/src/x y.rs' '.engineering/a.md'
expect_classify code docs/design/observe.md
# A planning path after a docs path keeps docs; the self-test lists docs paths last only.
expect_classify docs website/docs/a.md README.md

# --- within.sh: the child's status, a signal, the bound's form ---------------------------------

expect_within 3 "on a child that exits 3" 5 sh -c 'exit 3'
expect_within 143 "on a child that ends on SIGTERM" 5 sh -c 'kill -TERM $$'
expect_within 127 "on a command that does not exist" 5 "$work/no-such-command"
expect_within 2 "with a bound of 1.5" 1.5 true
expect_within 2 "with a bound of -1" -1 true
expect_within 2 "with an empty bound" '' true
expect_within 2 "with no command" 5
expect_within 0 "on true within 5 s" 5 true
expect_within 124 "on a 2-second sleep with a 1-second bound" 1 sleep 2

sh "$within" 5 sh -c 'echo out; echo err >&2' >"$work/within.out" 2>"$work/within.err"
cases=$((cases + 1))
[ "$(sed -n 1p "$work/within.out")" = out ] || fail "within does not pass the child's stdout through first"
cases=$((cases + 1))
grep -q '^err$' "$work/within.err" || fail "within does not pass the child's stderr through"
cases=$((cases + 1))
grep -Eq '^within: [0-9]+\.[0-9]{3} s of 5 s: ' "$work/within.out" || fail "within does not print its wall time against the bound: $(cat "$work/within.out")"

# --- check:postgres and CI's PostgreSQL job (story:postgres-lane-kills-slow-tests) -------------

ci=${CI_YML:-$root/.github/workflows/ci.yml}
taskfile=${TASKFILE:-$root/Taskfile.yml}
nextest_toml=${NEXTEST_TOML:-$root/.config/nextest.toml}

# Every job pins one cargo-nextest: one version in every job that installs it.
cases=$((cases + 1))
versions=$(sed -n "s/^ *NEXTEST_VERSION: *'\{0,1\}\([^']*\)'\{0,1\} *$/\1/p" "$ci" | sort -u)
pins=$(grep -c '^ *NEXTEST_VERSION:' "$ci" || true)
[ "$pins" -ge 2 ] && [ "$(printf '%s\n' "$versions" | wc -l)" -eq 1 ] ||
    fail "ci.yml pins cargo-nextest $pins time(s) with the version(s) [$(echo $versions)], want one version in every job that installs it"

# Prints "<archive> <digest>" for each step of a workflow that pins NEXTEST_SHA256, the archive
# being the target its cargo-nextest-$NEXTEST_VERSION-<target> download names, "?" when it names none.
nextest_pins() {
    awk '
        function flush() { if (sha != "") print (archive == "" ? "?" : archive), sha; sha = ""; archive = "" }
        /^  [^ #]/ || /^      - / { flush() }
        /^ *NEXTEST_SHA256:/ { sha = $2 }
        match($0, /cargo-nextest-\$NEXTEST_VERSION-[A-Za-z0-9_]+(-[A-Za-z0-9_]+)*/) {
            archive = substr($0, RSTART + length("cargo-nextest-$NEXTEST_VERSION-"), RLENGTH - length("cargo-nextest-$NEXTEST_VERSION-"))
        }
        END { flush() }' "$1"
}

# One digest per archive (story:macos-lanes-within-budget, D2): the Linux archive and the macOS
# archive each have one, and a pin whose step names no archive is a fault. Prints the faults.
nextest_digest_faults() {
    nextest_pins "$1" | sort -u | awk '
        { n[$1]++; seen = 1 }
        END {
            if (!seen) { print "ci.yml pins no cargo-nextest digest"; exit 1 }
            for (a in n) {
                if (a == "?") { print "a NEXTEST_SHA256 pin names no cargo-nextest archive"; bad = 1 }
                else if (n[a] > 1) { print "the cargo-nextest archive " a " is pinned with " n[a] " digests"; bad = 1 }
            }
            exit bad
        }'
}
cases=$((cases + 1))
digest_faults=$(nextest_digest_faults "$ci") || fail "ci.yml pins cargo-nextest with more than one digest for one archive: $digest_faults"

# The PostgreSQL job installs cargo-nextest before it runs the lane.
postgres_job=$(awk '/^  postgres:/{on=1; next} on && /^  [a-z]/{on=0} on' "$ci")
cases=$((cases + 1))
printf '%s\n' "$postgres_job" | awk '/Install cargo-nextest/{seen=1} /run: task check:postgres/{if (seen) ok=1} END{exit !ok}' ||
    fail "ci.yml's postgres job does not install cargo-nextest before it runs task check:postgres"

# check:postgres builds first, then runs its tests under nextest's postgres profile within 120 s.
lane=$(awk '/^  check:postgres:/{on=1; next} on && /^  [a-z]/{on=0} on' "$taskfile")
cases=$((cases + 1))
printf '%s\n' "$lane" | grep -q -E 'NEXTEST: (env -u NEXTEST_TEST_THREADS( -u CLOUDSPEC_ESS_[A-Z_]+)* )?cargo nextest run .*--profile postgres' ||
    fail "check:postgres does not run cargo nextest under the postgres profile"
cases=$((cases + 1))
printf '%s\n' "$lane" | awk '/--no-run/{built=1} /sh scripts\/within.sh [0-9]+ \{\{\.NEXTEST\}\}/{if (built) ok=1} END{exit !ok}' ||
    fail "check:postgres does not build with --no-run before its run under within.sh"

# check:postgres runs its tests in one call under within.sh, bounded within the step's 120 s: no
# case runs alone after the rest (story:postgres-lane-margin).
cases=$((cases + 1))
bounds=$(printf '%s\n' "$lane" | grep -o 'sh scripts/within.sh [0-9][0-9]*' | awk '{sum += $3; n++} END{print n + 0, sum + 0}')
set -- $bounds
[ "$1" -eq 1 ] && [ "$2" -le 120 ] ||
    fail "check:postgres runs $1 call(s) under within.sh whose bounds sum to $2 s, want one of at most 120 s"

# Every within.sh call of check:postgres runs {{.NEXTEST}}, the package set its --no-run built: another
# package set resolves other features and rebuilds inside the bound (a 2.9 s test took 26 s).
cases=$((cases + 1))
printf '%s\n' "$lane" | grep 'sh scripts/within.sh [0-9]' | grep -v -q 'within.sh [0-9][0-9]* {{\.NEXTEST}} ' &&
    fail "check:postgres runs a call under within.sh that is not {{.NEXTEST}}, so it may rebuild inside its bound"
cases=$((cases + 1))
printf '%s\n' "$lane" | grep -q 'test:slowest, vars: { NEXTEST_PROFILE: postgres }' ||
    fail "check:postgres does not print the ten slowest tests of its own profile"

# After its run, check:postgres fails on any test over 15 s, read from that run's own JUnit report
# (story:postgres-lane-margin-ci).
cases=$((cases + 1))
printf '%s\n' "$lane" | awk '/sh scripts\/within.sh [0-9]+ \{\{\.NEXTEST\}\}/{ran=1} /- sh scripts\/each-test-within.sh 15 target\/nextest\/postgres\/junit.xml$/{if (ran) ok=1} END{exit !ok}' ||
    fail "check:postgres does not run each-test-within.sh 15 on target/nextest/postgres/junit.xml after its run"

# The postgres profile kills a test at 60 s as the default does: it sets no timeout of its own.
cases=$((cases + 1))
awk '/^\[/{section=$0} /slow-timeout/{print section " " $0}' "$nextest_toml" >"$work/timeouts"
[ "$(cat "$work/timeouts")" = '[profile.default] slow-timeout = { period = "30s", terminate-after = 2 }' ] ||
    fail "nextest.toml's slow-timeout is not the default profile's 30 s x 2 alone: $(cat "$work/timeouts")"

# --- every nextest run of the Taskfile runs its profile's test threads --------------------------

# A build wrapper sets NEXTEST_TEST_THREADS to its own width, which beats a profile's test-threads:
# slot gives a job on a build node the node's free cores at the job's start, 1 or 2 on a busy node,
# and `task check` reaches its test step minutes later. Every cargo nextest run that runs tests (not
# a --no-run build) drops it, so its profile's count applies. Prints each Taskfile line that keeps it.
nextest_thread_faults() {
    awk '/cargo nextest run/ && !/--no-run/ && !/env -u NEXTEST_TEST_THREADS / { print FILENAME ":" FNR ": " $0 }' "$1"
}
cases=$((cases + 1))
thread_faults=$(nextest_thread_faults "$taskfile")
[ -z "$thread_faults" ] ||
    fail "a nextest run of the Taskfile keeps a build wrapper's NEXTEST_TEST_THREADS over its profile's test-threads: $thread_faults"
# The check refuses the test step of task check with NEXTEST_TEST_THREADS kept.
cases=$((cases + 1))
awk '/^  check:the_tests_pass_within_the_budget:/{on=1} on && /within.sh 120 env /{sub(/env -u NEXTEST_TEST_THREADS /, "env "); on=0} {print}' \
    "$taskfile" >"$work/Taskfile.threads.yml"
if cmp -s "$taskfile" "$work/Taskfile.threads.yml"; then
    fail "the stub that keeps NEXTEST_TEST_THREADS in check:the_tests_pass_within_the_budget changes nothing"
elif [ -z "$(nextest_thread_faults "$work/Taskfile.threads.yml")" ]; then
    fail "nextest_thread_faults passes a test step of task check that keeps NEXTEST_TEST_THREADS"
fi

# --- the test step, the PostgreSQL and the macOS lanes unset cloudspec's event and state variables -

# A run's tests read the variables a cloudspec-generated deployment sets, so the test step of task
# check and the NEXTEST lines of check:postgres:run and check:macos unset each of the five fixed
# names of the event delivery and the state directory (story:run-reads-cloudspec-events-environment,
# D7). Prints one line per lane and name left set.
cloudspec_events_unset_faults() {
    for lane in '  check:the_tests_pass_within_the_budget:' '  check:postgres:run:' '  check:macos:'; do
        line=$(awk -v lane="$lane" '$0 == lane {on=1; next} on && /^  [^ #]/{on=0} on && /cargo nextest run/ && !/--no-run/' "$1")
        [ -n "$line" ] || { echo "${lane# } has no nextest run"; continue; }
        for name in CLOUDSPEC_ESS_STATE_DIR CLOUDSPEC_ESS_EVENTS_URL CLOUDSPEC_ESS_EVENTS CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS CLOUDSPEC_ESS_EVENTS_CONSUMERS; do
            case " $line " in
            *" -u $name "*) ;;
            *) echo "${lane# } keeps $name" ;;
            esac
        done
    done
}
cases=$((cases + 1))
events_faults=$(cloudspec_events_unset_faults "$taskfile")
[ -z "$events_faults" ] ||
    fail "a nextest lane of the Taskfile keeps a cloudspec event or state variable: $events_faults"
# Each stub that drops one of the five names from one of the three lanes is refused.
for name in CLOUDSPEC_ESS_STATE_DIR CLOUDSPEC_ESS_EVENTS_URL CLOUDSPEC_ESS_EVENTS CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS CLOUDSPEC_ESS_EVENTS_CONSUMERS; do
    for lane in check:the_tests_pass_within_the_budget check:postgres:run check:macos; do
        cases=$((cases + 1))
        awk -v lane="  $lane:" -v drop=" -u $name " '$0 == lane {on=1; print; next} on && /^  [^ #]/{on=0} on && /cargo nextest run/ && !/--no-run/ {line = $0 " "; i = index(line, drop); if (i) $0 = substr(line, 1, i) substr(line, i + length(drop)); sub(/ $/, "")} {print}' \
            "$taskfile" >"$work/Taskfile.events.yml"
        if cmp -s "$taskfile" "$work/Taskfile.events.yml"; then
            fail "the stub that drops $name from $lane changes nothing"
        elif [ -z "$(cloudspec_events_unset_faults "$work/Taskfile.events.yml")" ]; then
            fail "cloudspec_events_unset_faults passes $lane without -u $name"
        fi
    done
done

# --- check:macos and CI's macOS job (story:macos-lanes-within-budget) ---------------------------

# The macOS job's lanes are the four cargo test lines it ran before: the packages they built and
# the tests they selected, as the NEXTEST line of check:macos and the macos profile's default-filter.
macos_nextest='env -u NEXTEST_TEST_THREADS -u CLOUDSPEC_ESS_SYSTEM_DIR -u CLOUDSPEC_ESS_PORT -u CLOUDSPEC_ESS_CALLER_HEADER -u CLOUDSPEC_ESS_SECRET_HEADER -u CLOUDSPEC_ESS_TRUSTED_CALLER_TOKEN -u CLOUDSPEC_ESS_SYSTEM -u CLOUDSPEC_ESS_DOMAIN -u CLOUDSPEC_ESS_TRUSTED_CALLER_HEADER -u CLOUDSPEC_ESS_STATE_DIR -u CLOUDSPEC_ESS_EVENTS_URL -u CLOUDSPEC_ESS_EVENTS -u CLOUDSPEC_ESS_EVENTS_TIMEOUT_MS -u CLOUDSPEC_ESS_EVENTS_CONSUMERS cargo nextest run --locked --profile macos -p spindle-spec -p spindle-capability -p spindle-kernel -p spindle-timer -p spindle-channel -p spindle-telemetry -p spindle-host -p spindle-conformance -p spindle-cli -p spindle-qemu -p spindle-firecracker'
macos_filter='package(=spindle-spec) | package(=spindle-capability) | package(=spindle-kernel) | package(=spindle-timer) | package(=spindle-channel) | package(=spindle-telemetry) | package(=spindle-host) | package(=spindle-conformance) | (binary_id(=spindle-cli::spindle-cli) & (test(~admit::) | test(~conform::) | test(~run::) | test(~replay::))) | (binary_id(=spindle-qemu::spindle-qemu) & test(~off_linux::)) | (binary_id(=spindle-firecracker::spindle-firecracker) & test(~off_linux::))'

# macos_install_checked <job> <VAR>: a step of the job pins <VAR>_SHA256 and checks its download
# with shasum -a 256 --check --strict on that variable, before the step that runs task check:macos.
macos_install_checked() {
    printf '%s\n' "$1" | awk -v var="$2" '
        function flush() { if (pinned && checked) good = 1; pinned = 0; checked = 0 }
        /^      - / { flush() }
        $0 ~ ("^ +" var "_SHA256: *[0-9a-f]+$") { pinned = 1 }
        index($0, "echo \"$" var "_SHA256  $RUNNER_TEMP/") && / \| shasum -a 256 --check --strict$/ { checked = 1 }
        /^ +run: task check:macos$/ { if (good) ok = 1 }
        END { exit !ok }'
}

# Prints one line per rule a copy of ci.yml, Taskfile.yml and .config/nextest.toml breaks, each
# opening with the rule's tag, and exits 1 on any.
macos_faults() {
    m_job=$(awk '/^  macos:$/{on=1; next} on && /^  [^ #]/{on=0} on' "$1")
    m_task=$(awk '/^  check:macos:$/{on=1; next} on && /^  [^ #]/{on=0} on' "$2")
    m_profile=$(awk '/^\[/{on = ($0 ~ /^\[\[?profile\.macos[].]/)} on' "$3")
    m_bad=0
    if [ -z "$m_job" ]; then
        echo "job: ci.yml has no macos job"
        m_bad=1
    fi
    # cargo test, its built-in alias t, and either after cargo's own options or a +toolchain.
    if printf '%s\n' "$m_job" | grep -q -E '(^|[^A-Za-z0-9_-])cargo( +[-+][^ ]*)* +(test|t)( |$)'; then
        echo "cargo-test: ci.yml's macOS job runs cargo test, outside the 60 s kill and the 120 s bound"
        m_bad=1
    fi
    # The test step: a name, the paths class as its only condition and task check:macos, nothing else.
    m_step=$(printf '%s\n' "$m_job" | awk '
        /^      - / { if (hit) printf "%s", step; step = ""; hit = 0 }
        { step = step $0 "\n" }
        /^ +run: task check:macos$/ { hit = 1 }
        END { if (hit) printf "%s", step }')
    m_extra=$(printf '%s\n' "$m_step" | grep -v -E -x "|      - name: [^ ].*|        if: steps\.paths\.outputs\.class == 'code'|        run: task check:macos" || true)
    if [ -z "$m_step" ] || [ "$(printf '%s\n' "$m_step" | grep -c -x '        run: task check:macos')" -ne 1 ] || [ -n "$m_extra" ]; then
        echo "task: ci.yml's macOS job has no one step that runs task check:macos alone under the paths class: [$(printf '%s' "$m_extra" | tr '\n' ';')]"
        m_bad=1
    fi
    # The job goes on after no failure, runs on no condition of its own and sets no nextest variable.
    m_vars=$(printf '%s\n' "$m_job" | grep -o 'NEXTEST_[A-Z0-9_]*' | sort -u | grep -v -x -e NEXTEST_VERSION -e NEXTEST_SHA256 || true)
    if printf '%s\n' "$m_job" | grep -q -E '^ *continue-on-error:|^    if:' || [ -n "$m_vars" ]; then
        echo "task: ci.yml's macOS job has continue-on-error, a job-level if: or the nextest variable(s) [$(echo $m_vars)]"
        m_bad=1
    fi
    if ! macos_install_checked "$m_job" NEXTEST; then
        echo "install-nextest: ci.yml's macOS job does not install cargo-nextest checked by shasum against NEXTEST_SHA256 before task check:macos"
        m_bad=1
    fi
    if ! macos_install_checked "$m_job" TASK; then
        echo "install-task: ci.yml's macOS job does not install go-task checked by shasum against TASK_SHA256 before task check:macos"
        m_bad=1
    fi
    if [ "$(printf '%s\n' "$m_task" | grep -c -x -F "      NEXTEST: $macos_nextest")" -ne 1 ]; then
        echo "nextest: check:macos's NEXTEST is not '$macos_nextest'"
        m_bad=1
    fi
    if ! printf '%s\n' "$m_task" | awk '$0 == "      - '\''{{.NEXTEST}} --no-run'\''" {built=1} $0 == "      - sh scripts/within.sh 120 {{.NEXTEST}}" {if (built) ok=1} END{exit !ok}'; then
        echo "no-run: check:macos does not build with {{.NEXTEST}} --no-run before its run under within.sh 120"
        m_bad=1
    fi
    # Every run is 'sh scripts/within.sh 120 {{.NEXTEST}}' to the end of its line, and the task has no
    # key but desc, vars (NEXTEST alone) and cmds: no ignore_error, platforms, status or sources.
    m_runs=$(printf '%s\n' "$m_task" | grep -E '^ +- ' | grep -E '\{\{\.NEXTEST\}\}|cargo nextest|cargo test' | grep -v -x -F "      - '{{.NEXTEST}} --no-run'" || true)
    m_keys=$(printf '%s\n' "$m_task" | grep -E '^    [^ #-]|^      [^ #-]|ignore_error' | grep -v -x -E '    (desc: .*|vars:|cmds:)|      NEXTEST: .*' || true)
    if [ -z "$m_runs" ] || printf '%s\n' "$m_runs" | grep -v -q -x -F '      - sh scripts/within.sh 120 {{.NEXTEST}}' || [ -n "$m_keys" ]; then
        echo "within: check:macos runs its tests outside sh scripts/within.sh 120 {{.NEXTEST}} or carries a key that lifts it: [$(printf '%s\n%s' "$m_runs" "$m_keys" | tr '\n' ';')]"
        m_bad=1
    fi
    if ! printf '%s\n' "$m_task" | grep -q -F 'defer: { task: test:slowest, vars: { NEXTEST_PROFILE: macos } }'; then
        echo "slowest: check:macos does not print the ten slowest tests of the macos profile"
        m_bad=1
    fi
    m_filter=$(printf '%s\n' "$m_profile" | awk '
        !on && /^default-filter *= *"""/ { on = 1; sub(/^default-filter *= *"""/, "") }
        on { if (index($0, "\"\"\"")) { sub(/""".*/, ""); print; exit } print; next }
        /^default-filter *= *"/ { sub(/^default-filter *= *"/, ""); sub(/"[^"]*$/, ""); print; exit }' |
        tr -s ' \n\t' '   ' | sed 's/^ //; s/ $//')
    if [ "$m_filter" != "$macos_filter" ]; then
        echo "filter: [profile.macos]'s default-filter is not the four cargo test lines' selection: [$m_filter]"
        m_bad=1
    fi
    if printf '%s\n' "$m_profile" | grep -q -E '^ *slow-timeout'; then
        echo "slow-timeout: [profile.macos] sets a slow-timeout of its own over the default profile's 60 s kill"
        m_bad=1
    fi
    if [ "$(printf '%s\n' "$m_profile" | grep -c -E '^ *test-threads')" -ne 1 ] ||
        ! printf '%s\n' "$m_profile" | grep -q -x -E 'test-threads *= *"num-cpus"'; then
        echo "threads: [profile.macos] does not run test-threads = \"num-cpus\", the runner's cores"
        m_bad=1
    fi
    if ! m_digests=$(nextest_digest_faults "$1"); then
        echo "digest: $m_digests"
        m_bad=1
    fi
    return "$m_bad"
}

# expect_macos_fault <tag> <what> <ci> <taskfile> <nextest.toml>: the copy fails with that rule.
expect_macos_fault() {
    cases=$((cases + 1))
    m_got=$(macos_faults "$3" "$4" "$5") && fail "check:macos rules pass a copy where $2"
    printf '%s\n' "$m_got" | grep -q "^$1: " || fail "check:macos rules give no '$1' fault where $2: [$m_got]"
}

mac=$work/macos
mkdir -p "$mac"
cp "$ci" "$mac/ci.yml"
cp "$taskfile" "$mac/Taskfile.yml"
cp "$nextest_toml" "$mac/nextest.toml"

# The tree, and unchanged copies of its three files, pass.
cases=$((cases + 1))
m_got=$(macos_faults "$ci" "$taskfile" "$nextest_toml") || fail "the tree breaks a check:macos rule: $m_got"
cases=$((cases + 1))
m_got=$(macos_faults "$mac/ci.yml" "$mac/Taskfile.yml" "$mac/nextest.toml") || fail "unchanged copies break a check:macos rule: $m_got"

# The macOS job runs cargo test in place of task check:macos.
sed 's/^\( *\)run: task check:macos$/\1run: cargo test --locked --no-fail-fast -p spindle-spec/' "$mac/ci.yml" >"$mac/ci-cargo-test.yml"
expect_macos_fault cargo-test "the macOS job runs cargo test" "$mac/ci-cargo-test.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"

# The macOS job runs cargo test beside task check:macos.
awk '{print} /^ +run: task check:macos$/{print ""; print "      - name: The doctests"; print "        run: cargo test --locked --doc -p spindle-capability"}' \
    "$mac/ci.yml" >"$mac/ci-cargo-test-beside.yml"
expect_macos_fault cargo-test "the macOS job runs cargo test after task check:macos" "$mac/ci-cargo-test-beside.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"

# check:macos runs nextest outside within.sh 120: bare, and under a larger bound.
sed '/^  check:macos:$/,/^  [^ #]/s/sh scripts\/within.sh 120 {{\.NEXTEST}}/{{.NEXTEST}}/' "$mac/Taskfile.yml" >"$mac/Taskfile-bare.yml"
expect_macos_fault within "check:macos runs {{.NEXTEST}} outside within.sh" "$mac/ci.yml" "$mac/Taskfile-bare.yml" "$mac/nextest.toml"
sed '/^  check:macos:$/,/^  [^ #]/s/sh scripts\/within.sh 120 {{\.NEXTEST}}/sh scripts\/within.sh 300 {{.NEXTEST}}/' "$mac/Taskfile.yml" >"$mac/Taskfile-300.yml"
expect_macos_fault within "check:macos runs {{.NEXTEST}} under within.sh 300" "$mac/ci.yml" "$mac/Taskfile-300.yml" "$mac/nextest.toml"

# check:macos runs without a --no-run build first.
sed '/^  check:macos:$/,/^  [^ #]/{/--no-run/d;}' "$mac/Taskfile.yml" >"$mac/Taskfile-no-build.yml"
expect_macos_fault no-run "check:macos runs without a --no-run build" "$mac/ci.yml" "$mac/Taskfile-no-build.yml" "$mac/nextest.toml"

# [profile.macos] sets a slow-timeout, in the profile and in an override of it.
sed 's/^\[profile\.macos\]$/&\nslow-timeout = { period = "300s" }/' "$mac/nextest.toml" >"$mac/nextest-slow.toml"
expect_macos_fault slow-timeout "[profile.macos] sets a slow-timeout" "$mac/ci.yml" "$mac/Taskfile.yml" "$mac/nextest-slow.toml"
{
    cat "$mac/nextest.toml"
    printf '%s\n' '' '[[profile.macos.overrides]]' 'filter = "all()"' 'slow-timeout = { period = "300s" }'
} >"$mac/nextest-slow-override.toml"
expect_macos_fault slow-timeout "an override of [profile.macos] sets a slow-timeout" "$mac/ci.yml" "$mac/Taskfile.yml" "$mac/nextest-slow-override.toml"

# The macOS job does not install cargo-nextest before task check:macos.
awk '/^  [^ #]/{job = ($0 == "  macos:"); drop = 0}
    job && /^      - /{drop = ($0 ~ /Install cargo-nextest/)} !drop' "$mac/ci.yml" >"$mac/ci-no-nextest.yml"
expect_macos_fault install-nextest "the macOS job does not install cargo-nextest" "$mac/ci-no-nextest.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"

# The macOS archive's digest differs between two pins of that archive; the same digest twice passes.
mac_pin=$(awk '/^  macos:$/{job=1; next} job && /^  [^ #]/{job=0}
    job && /^      - /{keep = ($0 ~ /Install cargo-nextest/)} job && keep' "$mac/ci.yml")
{
    cat "$mac/ci.yml"
    printf '%s\n' '' '  macos-again:' '    runs-on: macos-15' '    steps:'
    printf '%s\n' "$mac_pin" | sed 's/^\( *NEXTEST_SHA256: *\).*/\10000000000000000000000000000000000000000000000000000000000000000/'
} >"$mac/ci-two-digests.yml"
expect_macos_fault digest "the macOS archive is pinned with two digests" "$mac/ci-two-digests.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"
{
    cat "$mac/ci.yml"
    printf '%s\n' '' '  macos-again:' '    runs-on: macos-15' '    steps:'
    printf '%s\n' "$mac_pin"
} >"$mac/ci-same-digest.yml"
cases=$((cases + 1))
m_got=$(nextest_digest_faults "$mac/ci-same-digest.yml") || fail "one digest pinned twice for the macOS archive is a fault: $m_got"

# [profile.macos] runs the default profile's 8 threads on the 3-core runner.
sed '/^test-threads = "num-cpus"$/d' "$mac/nextest.toml" >"$mac/nextest-eight-threads.toml"
expect_macos_fault threads "[profile.macos] sets no test-threads" "$mac/ci.yml" "$mac/Taskfile.yml" "$mac/nextest-eight-threads.toml"

# The macOS job sets a nextest variable that changes the profile or the threads of the run.
sed 's/^  macos:$/&\n    env:\n      NEXTEST_PROFILE: default/' "$mac/ci.yml" >"$mac/ci-nextest-env.yml"
expect_macos_fault task "the macOS job sets NEXTEST_PROFILE" "$mac/ci-nextest-env.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"

# Adversary, wave 47 U1: copies that lift a bound or change the test set while every line the
# rules above read stays in place. Each must fail the check:macos rules.

# A1: the run under within.sh 120 swallows its own status, so neither a failed test nor the
# bound fails the step.
sed '/^  check:macos:$/,/^  [^ #]/s/^\( *- sh scripts\/within.sh 120 {{\.NEXTEST}}\)$/\1 || true/' \
    "$mac/Taskfile.yml" >"$mac/Taskfile-or-true.yml"
expect_macos_fault within "check:macos runs 'sh scripts/within.sh 120 {{.NEXTEST}} || true'" \
    "$mac/ci.yml" "$mac/Taskfile-or-true.yml" "$mac/nextest.toml"

# A2: the task ignores the error of every command it runs.
sed 's/^  check:macos:$/&\n    ignore_error: true/' "$mac/Taskfile.yml" >"$mac/Taskfile-ignore-error.yml"
expect_macos_fault within "check:macos sets ignore_error: true" \
    "$mac/ci.yml" "$mac/Taskfile-ignore-error.yml" "$mac/nextest.toml"

# A3: the macOS job's test step goes on when task check:macos fails.
sed 's/^\( *\)run: task check:macos$/&\n\1continue-on-error: true/' "$mac/ci.yml" >"$mac/ci-continue.yml"
expect_macos_fault task "the macOS job's test step has continue-on-error: true" \
    "$mac/ci-continue.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"

# A4: the macOS job's test step never runs.
awk '/^  [^ #]/{job = ($0 == "  macos:")}
    job && /^      - name: The in-process test lanes$/{step = 1}
    job && step && /^        if: /{print "        if: false"; step = 0; next} {print}' \
    "$mac/ci.yml" >"$mac/ci-if-false.yml"
expect_macos_fault task "the macOS job's test step has if: false" \
    "$mac/ci-if-false.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"

# A5: the macOS job downloads cargo-nextest and runs it without checking the pinned digest.
awk '/^  [^ #]/{job = ($0 == "  macos:")}
    job && /^      - /{step = ($0 ~ /Install cargo-nextest/)}
    job && step && /shasum/{next} {print}' "$mac/ci.yml" >"$mac/ci-unchecked.yml"
expect_macos_fault install-nextest "the macOS job never checks cargo-nextest against NEXTEST_SHA256" \
    "$mac/ci-unchecked.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"

# A6: the macos profile's default-filter drops one of the eight packages the old lines ran.
sed 's/ | package(=spindle-host)//' "$mac/nextest.toml" >"$mac/nextest-no-host.toml"
expect_macos_fault filter "the default-filter drops package(=spindle-host)" \
    "$mac/ci.yml" "$mac/Taskfile.yml" "$mac/nextest-no-host.toml"

# A7: check:macos runs past the default-filter, so the macOS job runs every test of the workspace.
sed '/^  check:macos:$/,/^  [^ #]/s/^\( *NEXTEST: .*cargo nextest run --locked --profile macos.*\)$/\1 --ignore-default-filter/' \
    "$mac/Taskfile.yml" >"$mac/Taskfile-no-filter.yml"
expect_macos_fault nextest "check:macos runs nextest with --ignore-default-filter" \
    "$mac/ci.yml" "$mac/Taskfile-no-filter.yml" "$mac/nextest.toml"

# A8: the macOS job runs cargo's built-in alias of cargo test beside task check:macos.
awk '{print} /^ +run: task check:macos$/{print ""; print "      - name: The doctests"; print "        run: cargo t --locked --doc -p spindle-capability"}' \
    "$mac/ci.yml" >"$mac/ci-cargo-t.yml"
expect_macos_fault cargo-test "the macOS job runs cargo t, the alias of cargo test" \
    "$mac/ci-cargo-t.yml" "$mac/Taskfile.yml" "$mac/nextest.toml"

# --- check:vm, vm:firecracker and CI's Firecracker VM job (story:firecracker-vm-cases-measured) ---

pins=${FIRECRACKER_PINS:-$root/scripts/firecracker-pins}
workflows=${WORKFLOWS:-$root/.github/workflows}
vm=$(awk '/^  check:vm:/{on=1; next} on && /^  [a-z]/{on=0} on' "$taskfile")
fetch_task=$(awk '/^  vm:firecracker:/{on=1; next} on && /^  [a-z]/{on=0} on' "$taskfile")

# vm:firecracker runs the fetch script on the one pin file into target/firecracker.
cases=$((cases + 1))
printf '%s\n' "$fetch_task" | grep -q -x -E ' *- sh scripts/firecracker-fetch.sh scripts/firecracker-pins target/firecracker' ||
    fail "vm:firecracker does not run 'sh scripts/firecracker-fetch.sh scripts/firecracker-pins target/firecracker'"

# check:vm runs vm:firecracker before its --no-run build.
cases=$((cases + 1))
printf '%s\n' "$vm" | awk '/- task: vm:firecracker$/{fetched=1} /--no-run/{if (fetched) ok=1} END{exit !ok}' ||
    fail "check:vm does not run vm:firecracker before its --no-run build"

# check:vm's test command sets both Firecracker variables to the fetched files, over the caller's.
cases=$((cases + 1))
run=$(printf '%s\n' "$vm" | grep 'sh scripts/within.sh' || true)
for want in "SPINDLE_FIRECRACKER='{{.ROOT_DIR}}/target/firecracker/firecracker'" \
    "SPINDLE_FIRECRACKER_KERNEL='{{.ROOT_DIR}}/target/firecracker/vmlinux'" \
    "SPINDLE_GUEST_BIN_DIR='{{.ROOT_DIR}}/target/x86_64-unknown-linux-musl/release'"; do
    printf '%s\n' "$run" | sed 's/ sh scripts\/within.sh.*//' | tr ' ' '\n' | sed 's/^ *- //' | grep -q -x -F -e "$want" ||
        fail "check:vm's test command does not set $want before sh scripts/within.sh: $run"
done

# CI has a job named Firecracker VM on ubuntu-24.04 whose last step runs task check:vm.
cases=$((cases + 1))
job=$(awk '/^  [a-z_-]+:$/{name=$0; next} /^    name: Firecracker VM$/{print name}' "$workflows/ci.yml")
[ "$(printf '%s\n' "$job" | grep -c .)" -eq 1 ] ||
    fail "ci.yml has $(printf '%s\n' "$job" | grep -c .) job(s) named Firecracker VM, want one"
key=$(printf '%s' "$job" | sed 's/^  //; s/:$//')
body=$(awk -v key="  $key:" '$0 == key {on=1; next} on && /^  [^ #]/{on=0} on' "$workflows/ci.yml")
cases=$((cases + 1))
[ "$(printf '%s\n' "$body" | grep -E '^ *runs-on:')" = '    runs-on: ubuntu-24.04' ] ||
    fail "ci.yml's Firecracker VM job does not run on ubuntu-24.04 alone: $(printf '%s\n' "$body" | grep -E '^ *runs-on:' | tr '\n' ';')"
cases=$((cases + 1))
last_step=$(printf '%s\n' "$body" | awk '/^      - /{step=""} {step = step $0 "\n"} END{printf "%s", step}' |
    grep -E '^ +(- )?run:' | sed -E 's/^ +(- )?run: *//')
[ "$last_step" = 'task check:vm' ] ||
    fail "ci.yml's Firecracker VM job's last step does not run task check:vm alone: $last_step"
cases=$((cases + 1))
[ "$(printf '%s\n' "$body" | grep -c 'task ')" -eq 1 ] ||
    fail "ci.yml's Firecracker VM job runs a task other than check:vm: $(printf '%s\n' "$body" | grep 'task ' | tr '\n' ';')"

# The pins live only in the pin file: no workflow names a pinned digest or a Firecracker variable.
cases=$((cases + 1))
for sum in $(awk '{ print $3 }' "$pins"); do
    if grep -r -n -F -e "$sum" "$workflows" >/dev/null; then
        fail "a workflow names the pinned digest $sum, which belongs only in $pins"
    fi
done
cases=$((cases + 1))
if grep -r -n 'SPINDLE_FIRECRACKER' "$workflows" >/dev/null; then
    fail "a workflow names SPINDLE_FIRECRACKER: check:vm sets it from the pin file's fetch"
fi

# Adversary, wave 42 U2: a failed Firecracker fetch does not cost the QEMU cases. Wave 41
# (story:vm-tests-under-the-runner-budget) kept the QEMU results on a host without Firecracker;
# check:vm now fetches Firecracker before its test step. With the fetch failing (no network, a
# release or kernel URL that is gone, a pin whose digest is wrong) the test step still runs, so
# the QEMU cases report and the Firecracker cases fail naming what is missing. Runs task check:vm
# with a cargo stub that builds and runs nothing and an sh stub whose fetch fails: no network call.
if command -v task >/dev/null 2>&1; then
    cases=$((cases + 1))
    stubs=$work/vm-fetch-fails
    mkdir -p "$stubs/bin"
    printf '%s\n' '#!/bin/sh' \
        'if [ "$1" = nextest ] && [ "$2" = run ]; then' \
        '    case " $* " in *" --no-run "*) exit 0 ;; esac' \
        "    printf '%s\\n' \"\$*\" >'$stubs/ran'" \
        'fi' \
        'exit 0' >"$stubs/bin/cargo"
    printf '%s\n' '#!/bin/sh' \
        'if [ "$1" = scripts/firecracker-fetch.sh ]; then' \
        '    echo "firecracker-fetch: (stub) the download of the release failed" >&2' \
        '    exit 1' \
        'fi' \
        'exec /bin/sh "$@"' >"$stubs/bin/sh"
    chmod 755 "$stubs/bin/cargo" "$stubs/bin/sh"
    vm_status=0
    PATH="$stubs/bin:$PATH" task -t "$taskfile" check:vm >"$stubs/log" 2>&1 || vm_status=$?
    if [ ! -f "$stubs/ran" ] || ! grep -q -e '--run-ignored all' "$stubs/ran"; then
        fail "check:vm with its Firecracker fetch failing (exit $vm_status) ran no test step, so no QEMU case ran: $(tr '\n' ' ' <"$stubs/log")"
    fi
    # And check:vm still fails: the failed fetch is not lost behind a test step that passed.
    cases=$((cases + 1))
    [ "$vm_status" -ne 0 ] ||
        fail "check:vm exited 0 with its Firecracker fetch failing: $(tr '\n' ' ' <"$stubs/log")"
fi

# check:vm lets a failed vm:firecracker go on to the test step and checks the fetched files after
# it, offline, so a failed fetch fails check:vm (story:firecracker-vm-cases-measured, round 2).
cases=$((cases + 1))
printf '%s\n' "$vm" | awk '
    /^      - task: vm:firecracker$/ { fetch = 1; next }
    fetch == 1 && /^        ignore_error: true$/ { fetch = 2; next }
    { if (fetch == 1) fetch = 0 }
    /sh scripts\/within.sh/ { if (fetch == 2) tested = 1 }
    /^      - sh scripts\/firecracker-fetch.sh --check scripts\/firecracker-pins target\/firecracker$/ { if (tested) ok = 1 }
    END { exit !ok }' ||
    fail "check:vm does not run vm:firecracker with ignore_error, then its test step, then 'sh scripts/firecracker-fetch.sh --check scripts/firecracker-pins target/firecracker'"

# --- pages.yml: Build documentation (story:docs-page-check-cached) -----------------------------

pages_yml=${PAGES_YML:-$root/.github/workflows/pages.yml}
pages_ci=${CI_YML:-$root/.github/workflows/ci.yml}

# The least time a cold compile of spindle-docs is given: the cold step time measured on main (499
# s, the slowest of the last 20 runs) plus 25 %. A limit set from the warm time fails the required
# job on every cache miss (a Cargo.lock or toolchain change). Since story:kpi-docs-figures (wave 52
# round 2) the compile runs in the untimed step "Build the page generator", whose timeout-minutes
# holds this floor; "Check generated pages" then times generation and a fresh cargo check only.
pages_bound_floor=624

# Prints one line per way the job named Build documentation in the workflow $1 departs from the
# story, against the Swatinem/rust-cache pin of the workflow $2; prints nothing when it holds. Each
# line starts with its tag: job, runs-on, cache, pin, order, toolchain, with, continue-on-error,
# within, bound, timeout, generator or planning.
pages_departures() {
    key=$(awk '/^  [a-z_-]+:$/{name=$0; next} /^    name: Build documentation$/{print name}' "$1")
    if [ "$(printf '%s\n' "$key" | grep -c .)" -ne 1 ]; then
        echo "job: $(printf '%s\n' "$key" | grep -c .) job(s) named Build documentation, want one"
        return
    fi
    ci_pins=$(sed -n 's/^ *- uses: Swatinem\/rust-cache@\([^ ]*\).*$/\1/p' "$2" | sort -u)
    if [ "$(printf '%s\n' "$ci_pins" | grep -c .)" -ne 1 ]; then
        echo "pin: ci.yml pins Swatinem/rust-cache at [$(echo $ci_pins)], want one commit"
        return
    fi
    awk -v key="$key" '$0 == key {on=1; next} on && /^  [^ #]/{on=0} on' "$1" |
        awk -v ci_pin="$ci_pins" -v floor="$pages_bound_floor" \
            -v want_if="steps.paths.outputs.class != 'planning'" '
        function value(line) { sub(/^ *(- )?[a-z-]+: */, "", line); return line }
        /^    runs-on:/ { runs_on = runs_on "[" value($0) "]"; nruns++ }
        /^    timeout-minutes:/ { timeout = value($0); next }
        /^    continue-on-error:/ { job_coe = value($0); next }
        /^      - / { step++ }
        step == 0 { next }
        /^ *(- )?uses: */ {
            uses = value($0)
            if (uses ~ /^Swatinem\/rust-cache@/) {
                caches++
                cache_step = step
                pin = uses
                sub(/^Swatinem\/rust-cache@/, "", pin)
                sub(/ .*$/, "", pin)
                rust[step] = 1
            }
            if (uses ~ /^dtolnay\/rust-toolchain@/) {
                toolchains++
                toolchain_step = step
                rust[step] = 1
            }
        }
        /^ *(- )?if: */ { cond[step] = value($0) }
        /^ *(- )?with:/ { with_[step] = 1 }
        /^ *(- )?continue-on-error:/ { coe[step] = value($0) }
        /^ *(- )?timeout-minutes:/ { step_timeout[step] = value($0) }
        /^ *(- )?name: */ { name[step] = value($0); next }
        /^ *(- )?run: */ { run[step] = value($0) }
        /(^|[ |;&(])cargo / {
            rust[step] = 1
            if (!first_cargo) first_cargo = step
        }
        END {
            if (nruns != 1 || runs_on != "[ubuntu-24.04]")
                print "runs-on: the job runs on " runs_on ", want ubuntu-24.04 alone"
            if (caches != 1)
                print "cache: " caches + 0 " Swatinem/rust-cache step(s), want one"
            else {
                if (pin != ci_pin)
                    print "pin: Swatinem/rust-cache@" pin ", ci.yml pins " ci_pin
                if (first_cargo && first_cargo < cache_step)
                    print "order: step " first_cargo " runs cargo before the rust-cache step " cache_step
                if (toolchains != 1 || toolchain_step > cache_step)
                    print "toolchain: " toolchains + 0 " rust-toolchain step(s), the last at step " toolchain_step + 0 ", want one before the rust-cache step " cache_step
                if (with_[cache_step])
                    print "with: the rust-cache step sets inputs, want none: its defaults cache target/ and save it"
            }
            if (job_coe != "")
                print "continue-on-error: the job sets continue-on-error: " job_coe
            checks = 0
            gens = 0
            for (s = 1; s <= step; s++) {
                if (s in coe)
                    print "continue-on-error: step " s " (" name[s] ") sets continue-on-error: " coe[s]
                if (rust[s] && cond[s] != want_if)
                    print "planning: step " s " (" name[s] ") is a Rust step whose if is [" cond[s] "], want [" want_if "]"
                if (name[s] == "Build the page generator") {
                    gens++
                    gen_step = s
                    if (run[s] != "cargo build --locked -p spindle-docs")
                        print "generator: Build the page generator runs [" run[s] "], want cargo build --locked -p spindle-docs"
                    if (step_timeout[s] * 60 < floor + 0)
                        print "generator: Build the page generator has timeout-minutes [" step_timeout[s] "], under the cold time plus 25 % (" floor " s)"
                }
                if (name[s] != "Check generated pages") continue
                checks++
                check_step = s
                r = run[s]
                if (r !~ /^sh scripts\/within\.sh [0-9][0-9]* cargo run --locked -p spindle-docs -- generate --check$/) {
                    print "within: Check generated pages runs [" r "], want sh scripts/within.sh <bound> cargo run --locked -p spindle-docs -- generate --check"
                    continue
                }
                bound = r
                sub(/^sh scripts\/within\.sh /, "", bound)
                sub(/ .*$/, "", bound)
                if (timeout == "" || bound + 0 >= timeout * 60)
                    print "bound: " bound " s is not under the job timeout of " timeout " minute(s)"
                if (step_timeout[s] + 0 != int((bound + 59) / 60))
                    print "timeout: Check generated pages has timeout-minutes [" step_timeout[s] "], want " int((bound + 59) / 60) ", its bound of " bound " s rounded up"
            }
            if (checks != 1)
                print "within: " checks " step(s) named Check generated pages, want one"
            # A bound under the cold time holds only when spindle-docs is compiled before the timed step.
            if (gens != 1)
                print "generator: " gens " step(s) named Build the page generator, want one before Check generated pages"
            else if (checks == 1 && gen_step > check_step)
                print "generator: Build the page generator is step " gen_step ", after Check generated pages (step " check_step ")"
        }'
}

# This tree holds.
cases=$((cases + 1))
pages_departures "$pages_yml" "$pages_ci" >"$work/pages.out"
[ ! -s "$work/pages.out" ] ||
    fail "pages.yml's Build documentation departs from story:docs-page-check-cached: $(tr '\n' ';' <"$work/pages.out")"

# A stub of this tree's pages.yml (or ci.yml) changed by one awk or sed program fails with its tag.
expect_pages() {
    tag=$1
    what=$2
    stub_ci=$3
    shift 3
    "$@" >"$work/pages.stub.yml"
    cases=$((cases + 1))
    if [ "$stub_ci" = ci ]; then
        cmp -s "$pages_ci" "$work/pages.stub.yml" && fail "pages.yml stub '$what' changes nothing in ci.yml"
        pages_departures "$pages_yml" "$work/pages.stub.yml" >"$work/pages.out"
    else
        cmp -s "$pages_yml" "$work/pages.stub.yml" && fail "pages.yml stub '$what' changes nothing in pages.yml"
        pages_departures "$work/pages.stub.yml" "$pages_ci" >"$work/pages.out"
    fi
    grep -q "^$tag: " "$work/pages.out" ||
        fail "pages.yml stub '$what' is not refused with '$tag': [$(tr '\n' ';' <"$work/pages.out")]"
}

expect_pages order "a cargo step before the rust-cache step" pages awk -v want_if="steps.paths.outputs.class != 'planning'" '
    /^      - uses: dtolnay\/rust-toolchain@/ { print "      - if: " want_if; print "        run: cargo fetch --locked" }
    { print }' "$pages_yml"
expect_pages order "the rust-cache step after Check generated pages" pages awk '
    /^      - uses: Swatinem\/rust-cache@/ { held = $0; hold = 1; next }
    hold && /^      - / { hold = 0 }
    hold { held = held "\n" $0; next }
    /^      - name: Build the Docusaurus site$/ { print held }
    { print }' "$pages_yml"
expect_pages pin "rust-cache at another commit than ci.yml" pages \
    sed 's/Swatinem\/rust-cache@[0-9a-f]*/Swatinem\/rust-cache@0000000000000000000000000000000000000000/' "$pages_yml"
expect_pages pin "rust-cache at a tag" pages sed 's/Swatinem\/rust-cache@[0-9a-f]*/Swatinem\/rust-cache@v2/' "$pages_yml"
expect_pages pin "ci.yml pinning two rust-cache commits" ci awk '
    !done && /- uses: Swatinem\/rust-cache@/ { sub(/@[0-9a-f]*/, "@0000000000000000000000000000000000000000"); done = 1 }
    { print }' "$pages_ci"
expect_pages within "Check generated pages outside within.sh" pages \
    sed 's/run: sh scripts\/within\.sh [0-9]* cargo run --locked -p spindle-docs -- generate --check$/run: cargo run --locked -p spindle-docs -- generate --check/' "$pages_yml"
# The warm bound of Check generated pages holds only behind the untimed compile (wave 52 round 2).
expect_pages generator "no Build the page generator step" pages awk '
    /^      - name: Build the page generator$/ { skip = 1; next }
    skip && /^      - / { skip = 0 }
    !skip { print }' "$pages_yml"
expect_pages generator "Build the page generator after Check generated pages" pages awk '
    /^      - name: Build the page generator$/ { held = $0; hold = 1; next }
    hold && /^      - / { hold = 0 }
    hold { held = held "\n" $0; next }
    { print }
    /^        run: sh scripts\/within\.sh [0-9]* cargo run --locked -p spindle-docs -- generate --check$/ { print held }' "$pages_yml"
expect_pages generator "Build the page generator with a timeout of 8 minutes, under the cold time plus 25 %" pages awk '
    /^      - / { on = 0 } /^      - name: Build the page generator$/ { on = 1 }
    on && /^        timeout-minutes:/ { print "        timeout-minutes: 8"; next } { print }' "$pages_yml"
expect_pages generator "Build the page generator without a timeout" pages awk '
    /^      - / { on = 0 } /^      - name: Build the page generator$/ { on = 1 }
    on && /^        timeout-minutes:/ { next } { print }' "$pages_yml"
expect_pages generator "Build the page generator building another package" pages \
    sed 's/^        run: cargo build --locked -p spindle-docs$/        run: cargo build --locked -p spindle-kpi/' "$pages_yml"
expect_pages planning "Build the page generator without the planning condition" pages awk '
    /^      - name: Build the page generator$/ { g = 1 }
    g && /^        if: / { print "        if: always()"; g = 0; next } { print }' "$pages_yml"
expect_pages bound "a bound of 900 s, the job timeout" pages sed 's/within\.sh [0-9]* cargo run/within.sh 900 cargo run/' "$pages_yml"
expect_pages cache "no rust-cache step" pages awk '
    /^      - uses: Swatinem\/rust-cache@/ { skip = 1; next }
    skip && /^      - / { skip = 0 }
    !skip { print }' "$pages_yml"
expect_pages runs-on "runs-on ubuntu-latest" pages sed 's/^    runs-on: ubuntu-24\.04$/    runs-on: ubuntu-latest/' "$pages_yml"
expect_pages planning "the rust-cache step without the planning condition" pages awk '
    /^      - uses: Swatinem\/rust-cache@/ { print; drop = 1; next }
    drop && /^      - / { drop = 0 }
    drop && /^        if: / { drop = 0; next }
    { print }' "$pages_yml"
expect_pages planning "a cargo step without the planning condition" pages awk '
    /^      - name: Bind the built site to its source commit$/ { bind = 1 }
    bind && /^        if: / { print "        if: always()"; bind = 0; next }
    { print }' "$pages_yml"

# Round 2 (adversary round 1 of wave 47 U2): the cache runs after the toolchain, takes no input,
# nothing turns a failed check green, and a hang of the check ends at its step timeout.
expect_pages toolchain "the rust-cache step before the toolchain step" pages awk '
    /^      - uses: Swatinem\/rust-cache@/ { held = $0; hold = 1; next }
    hold && /^      - / { hold = 0 }
    hold { held = held "\n" $0; next }
    { lines[++n] = $0 }
    END {
        for (i = 1; i <= n; i++) {
            if (lines[i] ~ /^      - uses: dtolnay\/rust-toolchain@/) print held
            print lines[i]
        }
    }' "$pages_yml"
expect_pages toolchain "no toolchain step" pages awk '
    /^      - uses: dtolnay\/rust-toolchain@/ { skip = 1; next }
    skip && /^      - / { skip = 0 }
    !skip { print }' "$pages_yml"
expect_pages continue-on-error "continue-on-error on Check generated pages" pages awk '
    { print }
    /^      - name: Check generated pages$/ { print "        continue-on-error: true" }' "$pages_yml"
expect_pages continue-on-error "continue-on-error on the rust-cache step" pages awk '
    { print }
    /^      - uses: Swatinem\/rust-cache@/ { print "        continue-on-error: true" }' "$pages_yml"
expect_pages continue-on-error "continue-on-error on the job" pages awk '
    { print }
    /^    timeout-minutes: / { print "    continue-on-error: true" }' "$pages_yml"
for input in 'cache-targets: false' 'save-if: false' 'workspaces: website'; do
    expect_pages with "rust-cache with $input" pages awk -v input="$input" '
        { print }
        /^      - uses: Swatinem\/rust-cache@/ { c = 1; next }
        c && /^        if: / { print "        with:"; print "          " input; c = 0 }' "$pages_yml"
done
expect_pages timeout "Check generated pages without a step timeout" pages awk '
    /^      - name: Check generated pages$/ { check = 1 }
    check && /^      - / && !/Check generated pages/ { check = 0 }
    check && /^        timeout-minutes: / { next }
    { print }' "$pages_yml"
expect_pages timeout "Check generated pages with a step timeout of 15 minutes" pages awk '
    /^      - name: Check generated pages$/ { check = 1 }
    check && /^      - / && !/Check generated pages/ { check = 0 }
    check && /^        timeout-minutes: / { print "        timeout-minutes: 15"; next }
    { print }' "$pages_yml"

# Adversary (story:docs-page-check-cached): stubs that depart from the story and that
# pages_departures must refuse with any tag.
expect_pages_refused() {
    what=$1
    shift
    "$@" >"$work/pages.stub.yml"
    cases=$((cases + 1))
    if cmp -s "$pages_yml" "$work/pages.stub.yml"; then
        fail "pages.yml stub '$what' changes nothing in pages.yml"
        return
    fi
    pages_departures "$work/pages.stub.yml" "$pages_ci" >"$work/pages.out"
    [ -s "$work/pages.out" ] ||
        fail "pages.yml stub '$what' is not refused: pages_departures prints nothing"
}

# D1: the rust-cache step runs after the toolchain step.
expect_pages_refused "the rust-cache step before the toolchain step" awk '
    /^      - uses: Swatinem\/rust-cache@/ { held = $0; hold = 1; next }
    hold && /^      - / { hold = 0 }
    hold { held = held "\n" $0; next }
    { lines[++n] = $0 }
    END {
        for (i = 1; i <= n; i++) {
            if (lines[i] ~ /^      - uses: dtolnay\/rust-toolchain@/) print held
            print lines[i]
        }
    }' "$pages_yml"
# Outcome: the bound and the check fail the required job; continue-on-error turns both green.
expect_pages_refused "continue-on-error on Check generated pages" awk '
    { print }
    /^      - name: Check generated pages$/ { print "        continue-on-error: true" }' "$pages_yml"
# Outcome: the step no longer compiles from nothing; a cache of the registry alone restores no target/.
expect_pages_refused "rust-cache with cache-targets: false" awk '
    { print }
    /^      - uses: Swatinem\/rust-cache@/ { c = 1; next }
    c && /^        if: / { print "        with:"; print "          cache-targets: false"; c = 0 }' "$pages_yml"

# --- pages.yml: the docs figures (story:kpi-docs-figures) ----------------------------------------

pages_kpi_catalogue=${KPI_DOCS_CATALOGUE:-$root/ess/kpi/docs.json}

# Prints one line per way the job Build documentation in the workflow $1 departs from
# story:kpi-docs-figures for the figures of the catalogue $2; prints nothing when it holds. Each
# figure's step is the one its measured_by names ("around the step <name> of
# .github/workflows/pages.yml"), so a docs figure added to the catalogue is held here too. Tags:
# kpi-within (the step is not timed by within.sh with WITHIN_RECORD), kpi-temp (the record file is
# not ${{ runner.temp }}/kpi/<id>), kpi-timeout, kpi-record, kpi-check and kpi-fetch.
pages_kpi_departures() {
    key=$(awk '/^  [a-z_-]+:$/{name=$0; next} /^    name: Build documentation$/{print name}' "$1")
    if [ "$(printf '%s\n' "$key" | grep -c .)" -ne 1 ]; then
        echo "kpi-check: $(printf '%s\n' "$key" | grep -c .) job(s) named Build documentation, want one"
        return
    fi
    jq -r '.figures[] | [.id, ((.measured_by | capture("around the step (?<s>.*) of \\.github/workflows/pages\\.yml") | .s) // "")] | join("\t")' \
        "$2" >"$work/pages.kpi.figures"
    awk -v key="$key" '$0 == key {on=1; next} on && /^  [^ #]/{on=0} on' "$1" |
        awk -v figures="$work/pages.kpi.figures" \
            -v want_if="steps.paths.outputs.class != 'planning'" \
            -v want_check="cargo run -q --locked -p spindle-kpi -- check --job docs --lane docs --against HEAD^1" \
            -v want_build="sh scripts/within.sh 180 sh -c 'npm --prefix website ci && npm --prefix website run build'" '
        function value(line) { sub(/^ *(- )?[A-Za-z_-]+: */, "", line); return line }
        BEGIN {
            FS = "\n"
            while ((getline line < figures) > 0) {
                nf++
                fid[nf] = line; sub(/\t.*$/, "", fid[nf])
                fstep[nf] = line; sub(/^[^\t]*\t?/, "", fstep[nf])
            }
        }
        /^    timeout-minutes:/ { job_timeout = value($0); next }
        /^          fetch-depth:/ { fetch = value($0) }
        /^      - / { step++ }
        step == 0 { next }
        /^ *(- )?if: */ { cond[step] = value($0) }
        /^ *(- )?timeout-minutes:/ { tmo[step] = value($0) }
        /^ *(- )?name: */ { name[step] = value($0); next }
        /^ *(- )?run: */ { run[step] = value($0) }
        /^          WITHIN_RECORD:/ { rec[step] = value($0) }
        END {
            if (fetch != "2")
                print "kpi-fetch: the checkout fetches depth [" fetch "], want 2 for --against HEAD^1"
            if (nf == 0)
                print "kpi-record: the catalogue holds no figure"
            bind = 0; checks = 0; check = 0
            for (s = 1; s <= step; s++) {
                if (name[s] == "Bind the built site to its source commit") bind = s
                if (run[s] == want_check) { checks++; check = s }
            }
            if (checks != 1)
                print "kpi-check: " checks " step(s) run [" want_check "], want one"
            else {
                if (!bind || check < bind)
                    print "kpi-check: the check is step " check ", want it after the provenance step " bind
                if (cond[check] != want_if)
                    print "kpi-check: the check step has if [" cond[check] "], want [" want_if "]"
            }
            timed = 0
            for (i = 1; i <= nf; i++) {
                id = fid[i]
                if (fstep[i] == "") {
                    print "kpi-record: " id ": its measured_by names no step of .github/workflows/pages.yml"
                    continue
                }
                t = 0; n = 0
                for (s = 1; s <= step; s++) if (name[s] == fstep[i]) { t = s; n++ }
                if (n != 1) {
                    print "kpi-within: " id ": " n " step(s) named " fstep[i] ", want one"
                    continue
                }
                if (run[t] !~ /^sh scripts\/within\.sh [0-9][0-9]* /)
                    print "kpi-within: " id ": " fstep[i] " runs [" run[t] "], not under sh scripts/within.sh <bound>"
                else {
                    bound = run[t]
                    sub(/^sh scripts\/within\.sh /, "", bound)
                    sub(/ .*$/, "", bound)
                    if (tmo[t] == "" || bound + 0 > tmo[t] * 60)
                        print "kpi-timeout: " id ": " fstep[i] " has timeout-minutes [" tmo[t] "], want one at or above its bound of " bound " s"
                    timed += tmo[t]
                }
                # D3: the bound of 180 s fails the build step before its timeout of 4 minutes ends it.
                if (fstep[i] == "Build the Docusaurus site" && run[t] != want_build)
                    print "kpi-within: " id ": " fstep[i] " runs [" run[t] "], want [" want_build "]"
                if (fstep[i] == "Build the Docusaurus site" && tmo[t] != "4")
                    print "kpi-timeout: " id ": " fstep[i] " has timeout-minutes [" tmo[t] "], want 4, above its bound of 180 s"
                if (rec[t] == "")
                    print "kpi-within: " id ": " fstep[i] " sets no WITHIN_RECORD"
                else if (rec[t] != "${{ runner.temp }}/kpi/" id)
                    print "kpi-temp: " id ": WITHIN_RECORD is [" rec[t] "], want ${{ runner.temp }}/kpi/" id
                want_record = "cargo run -q --locked -p spindle-kpi -- record " id " --from-file \"$RUNNER_TEMP/kpi/" id "\""
                r = 0; n = 0
                for (s = 1; s <= step; s++) if (run[s] == want_record) { r = s; n++ }
                if (n != 1)
                    print "kpi-record: " id ": " n " step(s) run [" want_record "], want one"
                else {
                    if (r < t || (check && r > check))
                        print "kpi-record: " id ": recorded in step " r ", want it after its step " t " and before the check step " check
                    if (cond[r] != want_if)
                        print "kpi-record: " id ": the record step has if [" cond[r] "], want [" want_if "]"
                }
            }
            if (timed > job_timeout + 0)
                print "kpi-timeout: the timed steps sum " timed " minute(s), over the job timeout of " job_timeout
        }'
}

# This tree holds; under it, the page check's run line of story:docs-page-check-cached is unchanged
# (pages_departures above, D10).
cases=$((cases + 1))
pages_kpi_departures "$pages_yml" "$pages_kpi_catalogue" >"$work/pages.out"
[ ! -s "$work/pages.out" ] ||
    fail "pages.yml's Build documentation departs from story:kpi-docs-figures: $(tr '\n' ';' <"$work/pages.out")"

# A stub of this tree's pages.yml changed by one awk or sed program fails with its tag.
expect_pages_kpi() {
    tag=$1
    what=$2
    shift 2
    "$@" >"$work/pages.stub.yml"
    cases=$((cases + 1))
    if cmp -s "$pages_yml" "$work/pages.stub.yml"; then
        fail "pages.yml stub '$what' changes nothing in pages.yml"
        return
    fi
    pages_kpi_departures "$work/pages.stub.yml" "$pages_kpi_catalogue" >"$work/pages.out"
    grep -q "^$tag: " "$work/pages.out" ||
        fail "pages.yml stub '$what' is not refused with '$tag': [$(tr '\n' ';' <"$work/pages.out")]"
}

# drop_in_step <step name> <line pattern>: this tree's pages.yml without the lines of that step that
# match the pattern.
drop_in_step() {
    awk -v step="$1" -v pat="$2" '
        /^      - / { on = 0 }
        $0 == "      - name: " step { on = 1 }
        on && $0 ~ pat { next }
        { print }' "$pages_yml"
}

expect_pages_kpi kpi-within "Check generated pages without WITHIN_RECORD" \
    drop_in_step "Check generated pages" '^        env:$|^          WITHIN_RECORD:'
expect_pages_kpi kpi-within "Build the Docusaurus site without WITHIN_RECORD" \
    drop_in_step "Build the Docusaurus site" '^        env:$|^          WITHIN_RECORD:'
expect_pages_kpi kpi-within "Build the Docusaurus site outside within.sh" \
    sed "s|run: sh scripts/within.sh 180 sh -c 'npm --prefix website ci && npm --prefix website run build'\$|run: npm --prefix website ci \&\& npm --prefix website run build|" "$pages_yml"
expect_pages_kpi kpi-within "Build the Docusaurus site timing npm run build alone" \
    sed "s|run: sh scripts/within.sh 180 sh -c 'npm --prefix website ci && npm --prefix website run build'\$|run: npm --prefix website ci \&\& sh scripts/within.sh 180 npm --prefix website run build|" "$pages_yml"
expect_pages_kpi kpi-timeout "Build the Docusaurus site without its timeout-minutes" \
    drop_in_step "Build the Docusaurus site" '^        timeout-minutes:'
expect_pages_kpi kpi-timeout "Build the Docusaurus site with a timeout of 3 minutes, its bound" \
    awk '/^      - / { on = 0 } $0 == "      - name: Build the Docusaurus site" { on = 1 }
        on && /^        timeout-minutes:/ { print "        timeout-minutes: 3"; next } { print }' "$pages_yml"
expect_pages_kpi kpi-timeout "Build the Docusaurus site with a timeout of 5 minutes, past the job's 15" \
    awk '/^      - / { on = 0 } $0 == "      - name: Build the Docusaurus site" { on = 1 }
        on && /^        timeout-minutes:/ { print "        timeout-minutes: 5"; next } { print }' "$pages_yml"
expect_pages_kpi kpi-temp "WITHIN_RECORD under target/" \
    sed 's|WITHIN_RECORD: \${{ runner.temp }}/kpi/docs.page_check_ms$|WITHIN_RECORD: target/kpi/within/docs.page_check_ms|' "$pages_yml"
expect_pages_kpi kpi-record "no record step for docs.build_ms" \
    awk 'function flush() { if (block !~ /record docs\.build_ms /) printf "%s", block; block = "" }
        /^      - / { flush() }
        { block = block $0 "\n" }
        END { flush() }' "$pages_yml"
expect_pages_kpi kpi-record "docs.page_check_ms recorded from another file" \
    sed 's|--from-file "\$RUNNER_TEMP/kpi/docs.page_check_ms"|--from-file target/kpi/within/docs.page_check_ms|' "$pages_yml"
expect_pages_kpi kpi-record "a record step without the planning condition" \
    awk '/^      - name: Record the page check.s time$/ { r = 1 }
        r && /^        if: / { print "        if: always()"; r = 0; next } { print }' "$pages_yml"
expect_pages_kpi kpi-check "no check step" \
    sed 's|cargo run -q --locked -p spindle-kpi -- check --job docs --lane docs --against HEAD^1|true|' "$pages_yml"
expect_pages_kpi kpi-check "the check of another job" \
    sed 's|-- check --job docs --lane docs|-- check --job gate --lane docs|' "$pages_yml"
expect_pages_kpi kpi-check "the check without --lane docs" \
    sed 's|-- check --job docs --lane docs|-- check --job docs --lane ci|' "$pages_yml"
expect_pages_kpi kpi-check "the check against main" \
    sed 's|--lane docs --against HEAD^1|--lane docs --against main|' "$pages_yml"
expect_pages_kpi kpi-check "the check through task" \
    sed 's|run: cargo run -q --locked -p spindle-kpi -- check --job docs --lane docs --against HEAD^1|run: task check:kpi JOB=docs LANES=docs KPI_AGAINST=HEAD^1|' "$pages_yml"
expect_pages_kpi kpi-check "the check before the provenance step" \
    awk '/^      - name: Hold the docs figures$/ { held = $0; hold = 1; next }
        hold && /^      - / { hold = 0 }
        hold { held = held "\n" $0; next }
        /^      - name: Bind the built site to its source commit$/ { print held }
        { print }' "$pages_yml"
expect_pages_kpi kpi-fetch "a checkout of depth 1" sed 's/^          fetch-depth: 2$/          fetch-depth: 1/' "$pages_yml"

# A docs figure added to the catalogue whose step is not timed is refused too.
cases=$((cases + 1))
jq '.figures += [.figures[0] | .id = "docs.typecheck_ms" | .measured_by = "spindle-kpi record --from-file of scripts/within.sh around the step Typecheck the Docusaurus site of .github/workflows/pages.yml"]' \
    "$pages_kpi_catalogue" >"$work/docs.stub.json"
pages_kpi_departures "$pages_yml" "$work/docs.stub.json" >"$work/pages.out"
grep -q '^kpi-within: docs.typecheck_ms: ' "$work/pages.out" ||
    fail "a catalogue figure on Typecheck the Docusaurus site is not refused with kpi-within: [$(tr '\n' ';' <"$work/pages.out")]"

# --- pages.yml: the docs figures, adversary of wave 52 (story:kpi-docs-figures) ------------------

pages_kpi_baseline=${KPI_DOCS_BASELINE:-$root/kpi/baseline/docs.json}

# A cold cache does not lock the docs figures red. Swatinem/rust-cache saves target/ in its post
# step only under `post-if: success() || env.CACHE_ON_FAILURE == 'true'` (its action.yml:74 at the
# pinned commit). A run that restores no cache (the toolchain or a CARGO_/RUST environment variable
# changed, or the one main cache evicted) compiles spindle-docs cold inside the timed step (286-499
# s in the 83 cold runs of 2026-11-28/29, main and pull requests), the check fails
# docs.page_check_ms as worse, the job fails, the post step does not save, and the next run restores
# nothing again, on main and on every pull request. It holds when the rust-cache step saves on
# failure, or when spindle-docs is compiled by an untimed step before the timed one.
cases=$((cases + 1))
pages_kpi_job=$(awk '/^  [a-z_-]+:$/{name=$0; next} /^    name: Build documentation$/{print name}' "$pages_yml")
awk -v key="$pages_kpi_job" '$0 == key {on=1; next} on && /^  [^ #]/{on=0} on' "$pages_yml" |
    awk '
        /^      - / { step++ }
        /^ *(- )?uses: *Swatinem\/rust-cache@/ { cache = step }
        step && step == cache && /^          cache-on-failure: *.?true.? *$/ { saves = 1 }
        /^ *(- )?name: Check generated pages$/ { timed = step }
        /^ *(- )?run: .*cargo build .*-p spindle-docs/ && step && !timed { built = 1 }
        END { exit !(saves || built) }' ||
    fail "pages.yml: a cold cache fails docs.page_check_ms, and the rust-cache step saves only on success, so no later run restores a cache: no cache-on-failure on the rust-cache step and no untimed cargo build of spindle-docs before Check generated pages"

# The band of a sampled docs figure admits every value its own seed admits. The seed's spread was
# read from step times of the jobs API (D1), whole seconds: a step of 12 s ran between 11 and 13 s,
# and within.sh, which the check compares, records milliseconds of the command alone (main run
# 46338052850: a step of 12 s, within.sh 11.945 s; the band of docs.page_check_ms starts at 11935
# ms). So the band covers the spread widened by one second on each side. That holds for a seed of
# second resolution only, every spread value (min, median, max) a multiple of 1000; a seed read in
# milliseconds (docs.page_check_ms from the page check's within line since wave 53) covers its own
# spread with no margin: a second on a 192 ms figure would ask for a band near 600 %.
# docs_band_departures <catalogue> <baseline>: one line per sampled docs figure whose band misses
# what its seed holds.
docs_band_departures() {
    jq -r --slurpfile cat "$1" '
        .figures[] | . as $b
        | ($cat[0].figures[] | select(.id == $b.id)) as $k
        | select($k.kind == "sampled")
        | ([((($b.value * ($k.tolerance.percent // 0)) + 99) / 100 | floor), ($k.tolerance.absolute // 0)] | max) as $band
        | ([$b.spread.min, $b.spread.median, $b.spread.max] | all(. % 1000 == 0)) as $seconds
        | (if $seconds then 1000 else 0 end) as $margin
        | select(($b.value - $band) > ($b.spread.min - $margin) or ($b.value + $band) < ($b.spread.max + $margin))
        | "\($b.id): band \($b.value - $band)..\($b.value + $band) ms, its seed \($b.spread.min)..\($b.spread.max) ms \(if $seconds then "in whole seconds, one second of margin" else "in milliseconds, no margin" end)"' \
        "$2"
}
cases=$((cases + 1))
docs_band_departures "$pages_kpi_catalogue" "$pages_kpi_baseline" >"$work/pages.band.out"
[ ! -s "$work/pages.band.out" ] ||
    fail "a docs band excludes values its seed holds at one second of resolution: $(tr '\n' ';' <"$work/pages.band.out")"

# The same check on stubs (story:kpi-sampled-band-holds-runner-spread, round 3).
# - docs.page_check_ms as wave 53 seeded it: 20 within lines of the page check in milliseconds
#   (46411284374/1..20: median 192, min 158, max 377) at 145 %, band 0..471: held.
# - the same seed at 95 %, band 9..375, misses its own max 377: refused.
# - docs.build_ms, a seed of step times in whole seconds (median 28000, min 19000, max 76000), at
#   172 %, band reaching 76160: covers the seed but not one second past it: refused.
docs_band_stub() { # <name> <id> <percent> <median> <min> <max>
    jq --arg id "$2" --argjson p "$3" '.figures |= map(if .id == $id then .tolerance = { percent: $p } else . end)' \
        "$pages_kpi_catalogue" >"$work/$1.catalogue.json"
    jq --arg id "$2" --argjson m "$4" --argjson lo "$5" --argjson hi "$6" '
        .figures |= map(if .id == $id
            then .value = $m | .spread = { runs: 20, median: $m, min: $lo, max: $hi, first_run: "a", last_run: "b" }
            else . end)' "$pages_kpi_baseline" >"$work/$1.baseline.json"
    docs_band_departures "$work/$1.catalogue.json" "$work/$1.baseline.json" | grep "^$2: " || true
}
cases=$((cases + 1))
out=$(docs_band_stub band-ms docs.page_check_ms 145 192 158 377)
[ -z "$out" ] ||
    fail "a docs band seeded in milliseconds is asked for a second of margin: $out"
cases=$((cases + 1))
out=$(docs_band_stub band-ms-short docs.page_check_ms 95 192 158 377)
[ -n "$out" ] ||
    fail "a docs band seeded in milliseconds that misses its own max is not refused"
cases=$((cases + 1))
out=$(docs_band_stub band-s-short docs.build_ms 172 28000 19000 76000)
[ -n "$out" ] ||
    fail "a docs band seeded in whole seconds that misses its seed by one second is not refused"

# --- the CI wall figures: Gate, macOS, Build documentation (story:kpi-ci-job-figures) ----------

wall_catalogue=${KPI_CI_CATALOGUE:-$root/ess/kpi/ci.json}
wall_span=${KPI_CI_SPAN:-$root/scripts/kpi-ci-span.sh}
wall_start='run: echo "KPI_JOB_STARTED=$(date +%s)" >> "$GITHUB_ENV"'
wall_name="Hold the job's wall time"
wall_upload="Upload the exact built site"
wall_code="steps.paths.outputs.class == 'code'"
wall_docs="steps.paths.outputs.class != 'planning'"

# wall_job <workflow> <job name>: the lines of the one job of that name, without its key line.
wall_job() {
    w_key=$(awk -v n="$2" '/^  [a-z_-]+:$/{key=$0; next} $0 == "    name: " n {print key}' "$1")
    [ "$(printf '%s\n' "$w_key" | grep -c .)" -eq 1 ] || return 1
    awk -v key="$w_key" '$0 == key {on=1; next} on && /^  [^ #]/{on=0} on' "$1"
}

# wall_departures <workflow> <job name> <figure job> <if> <step allowed after the wall step>: one
# line per way the job departs from story:kpi-ci-job-figures, each opening with its tag:
# wall-job, wall-start (the start step is not the job's first, before the checkout), wall-step,
# wall-last (a step after the wall step other than the one allowed), wall-if, wall-check (the
# record of ci.<job>.wall_ms and the check of lane ci against HEAD^1) or wall-cache (the
# rust-cache step has no id: cache, or the wall step does not read its cache-hit).
wall_departures() {
    if ! wall_job "$1" "$2" >"$work/wall.job"; then
        echo "wall-job: no one job named $2 in $1"
        return
    fi
    awk -v job="$3" -v want_if="$4" -v after="$5" -v start="$wall_start" -v wall="$wall_name" '
        function value(line) { sub(/^      (- |  )[a-z-]+: */, "", line); return line }
        /^      - / { step++ }
        step == 0 { next }
        { l = $0; sub(/^ */, "", l); line[step, ++lines[step]] = l }
        /^      (- |  )uses: / { uses[step] = value($0) }
        /^      (- |  )name: / { name[step] = value($0) }
        /^      (- |  )id: / { id[step] = value($0) }
        /^      (- |  )if: / { cond[step] = value($0) }
        END {
            rec = "cargo run -q --locked -p spindle-kpi -- record ci." job ".wall_ms "
            chk = "cargo run -q --locked -p spindle-kpi -- check --job " job " --lane ci --against HEAD^1"
            hit = "KPI_CACHE_HIT: ${{ steps.cache.outputs.cache-hit }}"
            for (s = 1; s <= step; s++) {
                for (i = 1; i <= lines[s]; i++) if (line[s, i] == start) { starts++; first = s }
                if (uses[s] ~ /^actions\/checkout@/ && !checkout) checkout = s
                if (uses[s] ~ /^Swatinem\/rust-cache@/) { caches++; cache = s }
                if (name[s] == wall) { walls++; w = s }
            }
            if (starts != 1)
                print "wall-start: " starts + 0 " step(s) write KPI_JOB_STARTED, want one"
            else if (first != 1 || !checkout || checkout < first || cond[first] != "")
                print "wall-start: the start step is step " first " with if [" cond[first] "], the checkout step " checkout + 0 "; want it first, before the checkout, on no condition"
            if (caches != 1)
                print "wall-cache: " caches + 0 " Swatinem/rust-cache step(s), want one"
            else if (id[cache] != "cache")
                print "wall-cache: the rust-cache step has id [" id[cache] "], want cache"
            if (walls != 1) {
                print "wall-step: " walls + 0 " step(s) named " wall ", want one"
                exit
            }
            for (s = w + 1; s <= step; s++)
                if (after == "" || name[s] != after)
                    print "wall-last: step " s " (" name[s] ") runs after the wall step, want " (after == "" ? "none" : after " alone")
            if (cond[w] != want_if)
                print "wall-if: the wall step has if [" cond[w] "], want [" want_if "]"
            for (i = 1; i <= lines[w]; i++) {
                if (index(line[w, i], rec) == 1) { recs++; at_rec = i }
                if (line[w, i] == chk) { chks++; at_chk = i }
                if (line[w, i] == hit) hits++
                if (line[w, i] == "run: |" && !at_run) at_run = i
            }
            # D14: the end time is read first, so nothing the step runs (a compile) is timed.
            # bash reads a single quote inside "${name:?word}" as an opening quote, so the step
            # ends in a syntax error once it reaches that line (PR 149, run 46411284374).
            for (i = at_run + 1; at_run && i <= lines[w]; i++)
                if (line[w, i] ~ /\$\{[^}]*'"'"'/)
                    print "wall-quote: the wall step'"'"'s run has a single quote inside ${...}: [" line[w, i] "]"
            if (!at_run || line[w, at_run + 1] != "ended=$(date +%s)")
                print "wall-end: the first line of the wall step'"'"'s run is [" line[w, at_run + 1] "], want ended=$(date +%s)"
            if (recs != 1)
                print "wall-check: the wall step records ci." job ".wall_ms " recs + 0 " time(s), want once"
            if (chks != 1)
                print "wall-check: the wall step runs [" chk "] " chks + 0 " time(s), want once"
            else if (recs == 1 && at_chk < at_rec)
                print "wall-check: the wall step checks before it records"
            if (hits != 1)
                print "wall-cache: the wall step does not set [" hit "]"
        }' "$work/wall.job"
}

# The three required jobs: workflow, job name, figure job, the if of the wall step, the step allowed after it.
wall_each() {
    "$@" "$pages_ci" Gate gate "$wall_code" ""
    "$@" "$pages_ci" macOS macos "$wall_code" ""
    "$@" "$pages_yml" "Build documentation" docs "$wall_docs" "$wall_upload"
}

wall_tree() { wall_departures "$@" | sed "s/^/$3: /"; }
cases=$((cases + 1))
wall_each wall_tree >"$work/wall.out"
[ ! -s "$work/wall.out" ] ||
    fail "a required job departs from story:kpi-ci-job-figures: $(tr '\n' ';' <"$work/wall.out")"

# expect_wall <tag> <what> <workflow stub> <job name> <figure job> <if> <after>: the stub departs with <tag>.
expect_wall() {
    w_tag=$1
    w_what=$2
    shift 2
    cases=$((cases + 1))
    if cmp -s "$1" "$pages_ci" || cmp -s "$1" "$pages_yml"; then
        fail "wall stub '$w_what' changes nothing"
        return
    fi
    wall_departures "$@" >"$work/wall.out"
    grep -q "^$w_tag: " "$work/wall.out" ||
        fail "wall stub '$w_what' is not refused with '$w_tag': [$(tr '\n' ';' <"$work/wall.out")]"
}

# wall_edit <workflow> <job name> <awk program>: the workflow with that program run on the job's
# lines alone (the variable job is 1 inside the job), every other line kept.
wall_edit() {
    awk -v n="$2" '
        /^  [a-z_-]+:$/ { job = 0 }
        $0 == "    name: " n { job = 1 }
        '"$3" "$1"
}

# Each required job without its start step, and with it after the checkout.
for w in "$pages_ci|Gate|gate|$wall_code|" "$pages_ci|macOS|macos|$wall_code|" "$pages_yml|Build documentation|docs|$wall_docs|$wall_upload"; do
    w_file=${w%%|*}; w_rest=${w#*|}
    w_job=${w_rest%%|*}; w_rest=${w_rest#*|}
    w_fig=${w_rest%%|*}; w_rest=${w_rest#*|}
    w_if=${w_rest%%|*}; w_after=${w_rest#*|}
    wall_edit "$w_file" "$w_job" '
        job && /^      - name: The job.s start$/ { skip = 1; next }
        skip && /^      - / { skip = 0 }
        !skip { print }' >"$work/wall.stub.yml"
    expect_wall wall-start "$w_job without the start step" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
    wall_edit "$w_file" "$w_job" '
        job && /^      - name: The job.s start$/ { held = $0; hold = 1; next }
        hold && /^      - / { hold = 0; after = 1 }
        hold { held = held "\n" $0; next }
        after && /^      - / && !/^      - uses: actions\/checkout@/ { print held; after = 0 }
        { print }' >"$work/wall.stub.yml"
    expect_wall wall-start "$w_job with the start step after the checkout" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
    wall_edit "$w_file" "$w_job" '
        { print }
        job && /^      - name: Hold the job.s wall time$/ { getline; print "        if: always()" }' >"$work/wall.stub.yml"
    expect_wall wall-if "$w_job's wall step on a planning-only change" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
    wall_edit "$w_file" "$w_job" '
        job && / -- check --job [a-z]* --lane ci --against HEAD\^1$/ { sub(/ --lane ci /, " --lane docs ") }
        { print }' >"$work/wall.stub.yml"
    expect_wall wall-check "$w_job's wall step checking lane docs" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
    wall_edit "$w_file" "$w_job" '
        job && / -- check --job [a-z]* --lane ci --against HEAD\^1$/ { sub(/ --lane ci /, " ") }
        { print }' >"$work/wall.stub.yml"
    expect_wall wall-check "$w_job's wall step without --lane ci" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
    wall_edit "$w_file" "$w_job" '
        job && /^        id: cache$/ { next }
        { print }' >"$work/wall.stub.yml"
    expect_wall wall-cache "$w_job's rust-cache step without id: cache" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
    wall_edit "$w_file" "$w_job" '
        job && /^          KPI_CACHE_HIT: / { next }
        { print }' >"$work/wall.stub.yml"
    expect_wall wall-cache "$w_job's wall step without KPI_CACHE_HIT" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
    # A step after the wall step, other than the upload.
    wall_edit "$w_file" "$w_job" '
        { print }
        job && /^      - name: Hold the job.s wall time$/ { on = 1 }
        on && /^          cargo run -q --locked -p spindle-kpi -- check / { print "      - name: After the wall step"; print "        run: sleep 30"; on = 0 }' >"$work/wall.stub.yml"
    expect_wall wall-last "$w_job with a step after the wall step" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
    wall_edit "$w_file" "$w_job" '
        job && /^          : "\$\{KPI_JOB_STARTED:\?/ { print "          : \"${KPI_JOB_STARTED:?the job'"'"'s start step set no KPI_JOB_STARTED}\""; next }
        { print }' >"$work/wall.stub.yml"
    expect_wall wall-quote "$w_job's wall step with a single quote inside \${...}" "$work/wall.stub.yml" "$w_job" "$w_fig" "$w_if" "$w_after"
done

# The cold run: each wall step's run text with KPI_CACHE_HIT=false and a cargo that fails when
# called prints not held: cache miss, exits 0 and calls nothing; with KPI_CACHE_HIT=true it records
# the figure and then checks lane ci. Each runs under bash -e, the shell GitHub runs `run:` with
# on Linux and macOS, and bash -n reads the whole text first, whichever branch a run takes.
wall_bin=$work/wall-bin
mkdir -p "$wall_bin"
cat >"$wall_bin/cargo" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$WALL_CALLS"
[ "${WALL_CARGO_FAILS:-0}" = 0 ]
EOF
chmod +x "$wall_bin/cargo"

# wall_run <workflow> <job name>: the run text of the job's wall step.
wall_run() {
    wall_job "$1" "$2" | awk -v wall="$wall_name" '
        /^      - / { inw = 0; inrun = 0 }
        $0 == "      - name: " wall { inw = 1; next }
        inw && /^        run: \|$/ { inrun = 1; next }
        inw && inrun && /^        [^ ]/ { inrun = 0 }
        inw && inrun { sub(/^          /, ""); print }'
}

wall_cold() {
    cases=$((cases + 1))
    wall_run "$1" "$2" >"$work/wall.$3.sh"
    if [ ! -s "$work/wall.$3.sh" ]; then
        fail "$2 has no wall step run text"
        return
    fi
    cases=$((cases + 1))
    bash -n "$work/wall.$3.sh" >"$work/wall.syntax.out" 2>&1 ||
        fail "$2's wall step is no bash script: [$(tr '\n' ';' <"$work/wall.syntax.out")]"
    started=$(($(date +%s) - 100))
    rm -f "$work/wall.calls"
    if (cd "$work" && PATH="$wall_bin:$PATH" WALL_CALLS="$work/wall.calls" WALL_CARGO_FAILS=1 \
        KPI_CACHE_HIT=false KPI_JOB_STARTED=$started bash -e "$work/wall.$3.sh") >"$work/wall.cold.out" 2>&1; then
        grep -q 'not held: cache miss' "$work/wall.cold.out" ||
            fail "$2's wall step on a cache miss does not print not held: cache miss: [$(tr '\n' ';' <"$work/wall.cold.out")]"
        [ ! -s "$work/wall.calls" ] ||
            fail "$2's wall step on a cache miss calls cargo: [$(tr '\n' ';' <"$work/wall.calls")]"
    else
        fail "$2's wall step on a cache miss exits non-zero: [$(tr '\n' ';' <"$work/wall.cold.out")]"
    fi
    cases=$((cases + 1))
    rm -f "$work/wall.calls"
    if (cd "$work" && PATH="$wall_bin:$PATH" WALL_CALLS="$work/wall.calls" \
        KPI_CACHE_HIT=true KPI_JOB_STARTED=$started bash -e "$work/wall.$3.sh") >"$work/wall.warm.out" 2>&1; then
        w_calls=$(cat "$work/wall.calls" 2>/dev/null || true)
        w_value=$(printf '%s\n' "$w_calls" | sed -n "1s/^run -q --locked -p spindle-kpi -- record ci\.$3\.wall_ms \([0-9]*\)\$/\1/p")
        if [ -z "$w_value" ] || [ "$(printf '%s\n' "$w_calls" | sed -n 2p)" != "run -q --locked -p spindle-kpi -- check --job $3 --lane ci --against HEAD^1" ] ||
            [ "$(printf '%s\n' "$w_calls" | grep -c .)" -ne 2 ]; then
            fail "$2's wall step with the cache restored does not record ci.$3.wall_ms and then check lane ci: [$(printf '%s' "$w_calls" | tr '\n' ';')]"
        elif [ $((w_value % 1000)) -ne 0 ] || [ "$w_value" -lt 100000 ] || [ "$w_value" -gt 160000 ]; then
            fail "$2's wall step records $w_value ms for a job started 100 s before it"
        fi
    else
        fail "$2's wall step with the cache restored exits non-zero: [$(tr '\n' ';' <"$work/wall.warm.out")]"
    fi
}
wall_cold "$pages_ci" Gate gate
wall_cold "$pages_ci" macOS macos
wall_cold "$pages_yml" "Build documentation" docs

# --- build.gate.test_build_ms holds the cache rule of the wall steps ------------------------------
# PR 163: a runner image moved its own stable from 1.100.0 to 1.100.1, the Gate's rust-cache key
# moved with it, the test build ran cold (457 s against the baseline 122744 ms) and check:kpi failed
# the Gate. scripts/kpi-cache-hit.sh holds the wall steps' rule for the figure: on CI
# (GITHUB_ACTIONS=true) with KPI_CACHE_HIT anything but true it prints not held and runs nothing,
# and check:kpi passes --not-held for it; a hit, and an off-CI run with KPI_CACHE_HIT unset, record
# and compare it as before.
cache_hit=$root/scripts/kpi-cache-hit.sh
ch_miss='kpi: build.gate.test_build_ms: not held: cache miss, the Rust cache was not restored by its exact key'
ch_bin=$work/cache-hit-bin
mkdir -p "$ch_bin"
cat >"$ch_bin/cargo" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$CH_CALLS"
EOF
chmod +x "$ch_bin/cargo"

# ch_env <env assignments>... -- <command>...: the command with GITHUB_ACTIONS and KPI_CACHE_HIT
# taken from the assignments alone.
ch_env() {
    ch_set=
    while [ "$1" != -- ]; do ch_set="$ch_set $1"; shift; done
    shift
    # shellcheck disable=SC2086
    env -u GITHUB_ACTIONS -u KPI_CACHE_HIT $ch_set CH_CALLS="$work/cache-hit.calls" PATH="$ch_bin:$PATH" "$@"
}

# ch_run <what> <miss|held> <env assignments>...: kpi-cache-hit.sh run with the figure's record.
ch_run() {
    ch_what=$1
    ch_want=$2
    shift 2
    cases=$((cases + 1))
    rm -f "$work/cache-hit.calls"
    if ! ch_out=$(ch_env "$@" -- sh "$cache_hit" run build.gate.test_build_ms cargo record build.gate.test_build_ms 2>&1); then
        fail "kpi-cache-hit.sh run, $ch_what, exits non-zero: [$ch_out]"
        return
    fi
    ch_calls=$(cat "$work/cache-hit.calls" 2>/dev/null || true)
    if [ "$ch_want" = miss ]; then
        [ "$ch_out" = "$ch_miss" ] && [ -z "$ch_calls" ] ||
            fail "kpi-cache-hit.sh run, $ch_what: want [$ch_miss] and no record, got [$ch_out], calls [$ch_calls]"
    else
        [ -z "$ch_out" ] && [ "$ch_calls" = "record build.gate.test_build_ms" ] ||
            fail "kpi-cache-hit.sh run, $ch_what: want the record and nothing printed, got [$ch_out], calls [$ch_calls]"
    fi
    cases=$((cases + 1))
    ch_flag=$(ch_env "$@" -- sh "$cache_hit" not-held build.gate.test_build_ms 2>&1) || {
        fail "kpi-cache-hit.sh not-held, $ch_what, exits non-zero: [$ch_flag]"
        return
    }
    if [ "$ch_want" = miss ]; then
        [ "$ch_flag" = "--not-held build.gate.test_build_ms" ] ||
            fail "kpi-cache-hit.sh not-held, $ch_what: want [--not-held build.gate.test_build_ms], got [$ch_flag]"
    else
        [ -z "$ch_flag" ] || fail "kpi-cache-hit.sh not-held, $ch_what: want nothing, got [$ch_flag]"
    fi
}
ch_run "on CI with KPI_CACHE_HIT=false" miss GITHUB_ACTIONS=true KPI_CACHE_HIT=false
ch_run "on CI with KPI_CACHE_HIT empty" miss GITHUB_ACTIONS=true KPI_CACHE_HIT=
ch_run "on CI without KPI_CACHE_HIT" miss GITHUB_ACTIONS=true
ch_run "on CI with KPI_CACHE_HIT=true" held GITHUB_ACTIONS=true KPI_CACHE_HIT=true
ch_run "off CI with KPI_CACHE_HIT unset" held
ch_run "off CI with KPI_CACHE_HIT=false" held KPI_CACHE_HIT=false
for ch_args in "" "run" "run build.gate.test_build_ms" "not-held" "not-held a b" "hold build.gate.test_build_ms true"; do
    cases=$((cases + 1))
    # shellcheck disable=SC2086
    if ch_env -- sh "$cache_hit" $ch_args >/dev/null 2>&1; then
        fail "kpi-cache-hit.sh [$ch_args] exits 0, want a usage error"
    fi
done

# The test step's record of build.gate.test_build_ms, the one line of check:the_tests_pass_within_the_budget
# that records it, run from the repository root with a cargo that only logs its arguments.
ch_record=$(awk '$0 == "  check:the_tests_pass_within_the_budget:" {on=1; next} on && /^  [^ #]/ {on=0}
    on && /^      - / && / record build\.gate\.test_build_ms / {sub(/^      - /, ""); print}' "$root/Taskfile.yml")
cases=$((cases + 1))
if [ "$(printf '%s\n' "$ch_record" | grep -c .)" -ne 1 ]; then
    fail "check:the_tests_pass_within_the_budget has $(printf '%s\n' "$ch_record" | grep -c .) line(s) recording build.gate.test_build_ms, want one: [$ch_record]"
else
    ch_want_call='run -q --locked -p spindle-kpi -- record build.gate.test_build_ms --from-file target/kpi/within/build.gate.test_build_ms'
    for ch in "miss|GITHUB_ACTIONS=true KPI_CACHE_HIT=false" "held|GITHUB_ACTIONS=true KPI_CACHE_HIT=true" "held|"; do
        ch_want=${ch%%|*}
        ch_set=${ch#*|}
        cases=$((cases + 1))
        rm -f "$work/cache-hit.calls"
        # shellcheck disable=SC2086
        if ! ch_out=$(cd "$root" && ch_env $ch_set -- sh -c "$ch_record" 2>&1); then
            fail "the test step's record line with [$ch_set] exits non-zero: [$ch_out]"
            continue
        fi
        ch_calls=$(cat "$work/cache-hit.calls" 2>/dev/null || true)
        if [ "$ch_want" = miss ]; then
            [ "$ch_out" = "$ch_miss" ] && [ -z "$ch_calls" ] ||
                fail "the test step's record line on a cache miss: want [$ch_miss] and no cargo call, got [$ch_out], calls [$ch_calls]"
        else
            [ "$ch_calls" = "$ch_want_call" ] ||
                fail "the test step's record line with [$ch_set]: want cargo [$ch_want_call], got [$ch_calls] [$ch_out]"
        fi
    done
fi

# check:kpi through task itself with a cargo that only logs its arguments: --not-held
# build.gate.test_build_ms on a CI miss, and not on a hit or off CI.
for ch in "miss|GITHUB_ACTIONS=true KPI_CACHE_HIT=false" "held|GITHUB_ACTIONS=true KPI_CACHE_HIT=true" "held|"; do
    ch_want=${ch%%|*}
    ch_set=${ch#*|}
    cases=$((cases + 1))
    rm -f "$work/cache-hit.calls"
    # shellcheck disable=SC2086
    if ! ch_out=$(cd "$root" && ch_env $ch_set KPI_AGAINST=none -- "${TASK:-task}" --taskfile "$root/Taskfile.yml" check:kpi 2>&1); then
        fail "task check:kpi with [$ch_set] and a logging cargo exits non-zero: [$ch_out]"
        continue
    fi
    ch_calls=$(cat "$work/cache-hit.calls" 2>/dev/null || true)
    case $ch_calls in
    "run -q --locked -p spindle-kpi -- check --job gate --lane runtime,test,build --against none --measured target/kpi/measured"*) ;;
    *)
        fail "task check:kpi with [$ch_set] does not run spindle-kpi check of the gate: [$ch_calls]"
        continue
        ;;
    esac
    case "$ch_want $ch_calls " in
    "miss "*" --not-held build.gate.test_build_ms "*) ;;
    "held "*" --not-held "*) fail "task check:kpi with [$ch_set] holds nothing back and passes --not-held: [$ch_calls]" ;;
    "held "*) ;;
    *) fail "task check:kpi on a CI cache miss does not pass --not-held build.gate.test_build_ms: [$ch_calls]" ;;
    esac
done

# The Gate step reads the rust-cache step's cache-hit, as the wall step does.
# gate_step_departures <ci.yml>: one line per fault.
gate_step_departures() {
    wall_job "$1" Gate | awk '
        /^      - / { gate = ($0 == "      - name: Gate") }
        gate && /^        run: / { run = $0 }
        gate && $0 == "          KPI_CACHE_HIT: ${{ steps.cache.outputs.cache-hit }}" { hits++ }
        END {
            if (run != "        run: task check") print "gate-step: no step named Gate runs task check: [" run "]"
            if (hits != 1) print "gate-step: the Gate step sets KPI_CACHE_HIT from steps.cache.outputs.cache-hit " hits + 0 " time(s), want once"
        }'
}
cases=$((cases + 1))
gate_step_departures "$pages_ci" >"$work/gate-step.out"
[ ! -s "$work/gate-step.out" ] || fail "ci.yml's Gate step: $(tr '\n' ';' <"$work/gate-step.out")"
cases=$((cases + 1))
awk '/^      - / { gate = ($0 == "      - name: Gate") } gate && /^          KPI_CACHE_HIT: / { next } { print }' \
    "$pages_ci" >"$work/gate-step.stub.yml"
if cmp -s "$pages_ci" "$work/gate-step.stub.yml"; then
    fail "the Gate step stub without KPI_CACHE_HIT changes nothing"
else
    gate_step_departures "$work/gate-step.stub.yml" | grep -q '^gate-step: ' ||
        fail "a Gate step without KPI_CACHE_HIT is not refused"
fi

# --- The rust-cache key holds the pinned toolchain alone -----------------------------------------
# Swatinem/rust-cache (at the pinned commit, src/config.ts) hashes the version of every toolchain
# `rustup toolchain list` names into its key; add-rust-environment-hash-key: false would drop that
# hash and the Cargo.lock and manifest hash with it, so the key would never change and the cache
# would never be saved again. Instead each job runs scripts/only-the-pinned-toolchain.sh as the step
# right before its rust-cache step, on the same condition, and every toolchain step installs the
# channel rust-toolchain.toml pins.
tc_pin=$(sed -n 's/^channel *= *"\([^"]*\)" *$/\1/p' "$root/rust-toolchain.toml")

# toolchain_departures <workflow>: one line per fault, each opening with toolchain-key.
toolchain_departures() {
    awk -v pin="$tc_pin" -v q="'" -v prune="sh scripts/only-the-pinned-toolchain.sh" '
        function value(line) { sub(/^ *(- )?[a-z-]+: */, "", line); gsub(q, "", line); gsub(/"/, "", line); return line }
        function flush(   s) {
            for (s = 1; s <= n; s++) {
                if (uses[s] ~ /^dtolnay\/rust-toolchain@/ && tc[s] != pin)
                    print "toolchain-key: job " job ": the toolchain step installs [" tc[s] "], rust-toolchain.toml pins " pin
                if (uses[s] !~ /^Swatinem\/rust-cache@/) continue
                caches++
                if (s == 1 || run[s - 1] != prune)
                    print "toolchain-key: job " job ": the step before the rust-cache step runs [" run[s - 1] "], want " prune
                else if (cond[s - 1] != cond[s])
                    print "toolchain-key: job " job ": the step before the rust-cache step has if [" cond[s - 1] "], the rust-cache step [" cond[s] "]"
            }
            split("", uses); split("", tc); split("", run); split("", cond)
            n = 0
        }
        /^  [a-z_-]+:$/ { flush(); job = $1; sub(/:$/, "", job); next }
        /^      - / { n++ }
        n == 0 { next }
        /^      (- |  )uses: / { uses[n] = value($0) }
        /^      (- |  )run: / { run[n] = value($0) }
        /^      (- |  )if: / { cond[n] = value($0) }
        /^          toolchain: / { tc[n] = value($0) }
        END { flush(); if (!caches) print "toolchain-key: no Swatinem/rust-cache step" }' "$1"
}
for tc_file in "$pages_ci" "$pages_yml"; do
    cases=$((cases + 1))
    toolchain_departures "$tc_file" >"$work/toolchain.out"
    [ ! -s "$work/toolchain.out" ] || fail "${tc_file##*/}: $(tr '\n' ';' <"$work/toolchain.out")"
done
# release.yml restores no Rust cache; its toolchain steps install the pin all the same.
cases=$((cases + 1))
toolchain_departures "$root/.github/workflows/release.yml" |
    grep -vx 'toolchain-key: no Swatinem/rust-cache step' >"$work/toolchain.out" || true
[ ! -s "$work/toolchain.out" ] || fail "release.yml: $(tr '\n' ';' <"$work/toolchain.out")"

# expect_toolchain <what> <workflow> <awk program>: the workflow changed by the program is refused.
expect_toolchain() {
    cases=$((cases + 1))
    awk "$3" "$2" >"$work/toolchain.stub.yml"
    if cmp -s "$2" "$work/toolchain.stub.yml"; then
        fail "toolchain stub '$1' changes nothing"
        return
    fi
    toolchain_departures "$work/toolchain.stub.yml" >"$work/toolchain.out"
    grep -q '^toolchain-key: ' "$work/toolchain.out" || fail "toolchain stub '$1' is not refused"
}
# Each job with a rust-cache step, without the step before it.
for tc in "$pages_ci|check" "$pages_ci|postgres" "$pages_ci|macos" "$pages_ci|firecracker" "$pages_yml|build"; do
    tc_file=${tc%%|*}
    tc_job=${tc#*|}
    # Each step is held until the next one starts and dropped when it is the job's toolchain step.
    expect_toolchain "job $tc_job without only-the-pinned-toolchain.sh" "$tc_file" '
        function out() { if (!(drop && buf ~ /\n        run: sh scripts\/only-the-pinned-toolchain\.sh\n/)) printf "%s", buf; buf = "" }
        /^[^ ]/ || /^  [^ ]/ { out(); drop = ($0 == "  '"$tc_job"':"); print; next }
        /^      - / { out() }
        { buf = buf $0 "\n" }
        END { out() }'
done
expect_toolchain "the step before the rust-cache step on another condition" "$pages_yml" '
    /^        run: sh scripts\/only-the-pinned-toolchain\.sh$/ { for (i = n; i > 0 && lines[i] !~ /^      - /; i--) if (lines[i] ~ /^        if: /) lines[i] = "        if: always()" }
    { lines[++n] = $0 }
    END { for (i = 1; i <= n; i++) print lines[i] }'
expect_toolchain "a toolchain step installing 1.99.0 in the postgres job" "$pages_ci" '
    /^  [a-z_-]+:$/ { job = ($0 == "  postgres:") }
    job && /^          toolchain: / { print "          toolchain: '"'"'1.99.0'"'"'"; next }
    { print }'

# scripts/only-the-pinned-toolchain.sh on a stub rustup whose toolchains are the lines of a file.
tc_bin=$work/toolchain-bin
mkdir -p "$tc_bin"
cat >"$tc_bin/rustup" <<'EOF'
#!/bin/sh
case "$1 $2" in
"toolchain list") cat "$RUSTUP_STATE" ;;
"toolchain uninstall")
    [ "$3" != sticky-x86_64-unknown-linux-gnu ] || exit 1
    grep -qxF "$3" "$RUSTUP_STATE" || exit 1
    grep -vxF "$3" "$RUSTUP_STATE" >"$RUSTUP_STATE.new" || true
    mv "$RUSTUP_STATE.new" "$RUSTUP_STATE"
    ;;
*) exit 3 ;;
esac
EOF
chmod +x "$tc_bin/rustup"
printf '[toolchain]\nchannel = "1.98.1"\ncomponents = ["rustfmt", "clippy"]\n' >"$work/toolchain.toml"

# tc_case <what> <want exit: 0|1> <want left> <toolchains>...: the script on those toolchains.
tc_case() {
    tc_what=$1
    tc_exit=$2
    tc_left=$3
    shift 3
    cases=$((cases + 1))
    printf '%s\n' "$@" >"$work/toolchains"
    tc_status=0
    PATH="$tc_bin:$PATH" RUSTUP_STATE="$work/toolchains" RUST_TOOLCHAIN_FILE="$work/toolchain.toml" \
        sh "$root/scripts/only-the-pinned-toolchain.sh" >"$work/toolchain.run.out" 2>&1 || tc_status=$?
    tc_now=$(tr '\n' ' ' <"$work/toolchains")
    if [ "$tc_exit" = 0 ] && [ "$tc_status" -ne 0 ]; then
        fail "only-the-pinned-toolchain.sh, $tc_what, exits $tc_status: [$(tr '\n' ';' <"$work/toolchain.run.out")]"
    elif [ "$tc_exit" != 0 ] && [ "$tc_status" -eq 0 ]; then
        fail "only-the-pinned-toolchain.sh, $tc_what, exits 0, want a failure: [$(tr '\n' ';' <"$work/toolchain.run.out")]"
    elif [ "$tc_now" != "$tc_left" ]; then
        fail "only-the-pinned-toolchain.sh, $tc_what, leaves [$tc_now], want [$tc_left]"
    fi
}
tc_case "the image's stable beside the pin" 0 "1.98.1-x86_64-unknown-linux-gnu " \
    stable-x86_64-unknown-linux-gnu 1.98.1-x86_64-unknown-linux-gnu
tc_case "the pin alone" 0 "1.98.1-x86_64-unknown-linux-gnu " 1.98.1-x86_64-unknown-linux-gnu
tc_case "nightly, 1.100.1 and 1.98 beside the pin" 0 "1.98.1-aarch64-apple-darwin " \
    nightly-aarch64-apple-darwin 1.98.1-aarch64-apple-darwin 1.100.1-aarch64-apple-darwin 1.98-aarch64-apple-darwin
tc_case "without the pin" 1 "" stable-x86_64-unknown-linux-gnu
tc_case "a toolchain that does not uninstall" 1 "sticky-x86_64-unknown-linux-gnu 1.98.1-x86_64-unknown-linux-gnu " \
    sticky-x86_64-unknown-linux-gnu 1.98.1-x86_64-unknown-linux-gnu
printf '[toolchain]\ncomponents = ["rustfmt"]\n' >"$work/toolchain.toml"
tc_case "a toolchain file without a channel" 1 "stable-x86_64-unknown-linux-gnu 1.98.1-x86_64-unknown-linux-gnu " \
    stable-x86_64-unknown-linux-gnu 1.98.1-x86_64-unknown-linux-gnu

# measured_by: where the wall step is not the job's last, the figure's measured_by does not say
# "in the last step" and names the step after it (D10).
# wall_measured_by <catalogue> <workflow> <job name> <figure job>: one line per fault.
wall_measured_by() {
    w_text=$(jq -r --arg id "ci.$4.wall_ms" '.figures[] | select(.id == $id) | .measured_by' "$1")
    [ -n "$w_text" ] || { echo "ci.$4.wall_ms has no measured_by in $1"; return; }
    w_next=$(wall_job "$2" "$3" | awk -v wall="$wall_name" '
        /^      - / { if (seen) { s = $0; sub(/^      - name: /, "", s); print s; exit } }
        $0 == "      - name: " wall { seen = 1 }')
    case $w_text in
    *"of the $3 job of .github/workflows/${2##*/}"*) ;;
    *) echo "ci.$4.wall_ms: measured_by does not name the $3 job of .github/workflows/${2##*/}: $w_text" ;;
    esac
    [ -n "$w_next" ] || return 0
    case $w_text in
    *"in the last step"*) echo "ci.$4.wall_ms: measured_by says in the last step, and $w_next runs after the wall step: $w_text" ;;
    esac
    case $w_text in
    *"before the step $w_next"*) ;;
    *) echo "ci.$4.wall_ms: measured_by does not name the step before $w_next: $w_text" ;;
    esac
}
cases=$((cases + 1))
{
    wall_measured_by "$wall_catalogue" "$pages_ci" Gate gate
    wall_measured_by "$wall_catalogue" "$pages_ci" macOS macos
    wall_measured_by "$wall_catalogue" "$pages_yml" "Build documentation" docs
} >"$work/wall.out"
[ ! -s "$work/wall.out" ] || fail "a measured_by of lane ci departs from D10: $(tr '\n' ';' <"$work/wall.out")"
cases=$((cases + 1))
jq '(.figures[] | select(.id == "ci.docs.wall_ms") | .measured_by) = "spindle-kpi record in the last step of the Build documentation job of .github/workflows/pages.yml (story:kpi-ci-job-figures)"' \
    "$wall_catalogue" >"$work/ci.stub.json"
wall_measured_by "$work/ci.stub.json" "$pages_yml" "Build documentation" docs >"$work/wall.out"
grep -q 'says in the last step' "$work/wall.out" ||
    fail "a docs measured_by that says in the last step is not refused: [$(tr '\n' ';' <"$work/wall.out")]"

# The band of each wall figure admits every value of its seed widened by one second on each side:
# the seed reads step times of the jobs API and the wall step reads date +%s, both whole seconds,
# so one span can come out a second apart (as the docs bands above, wave 52).
wall_baseline=${KPI_CI_BASELINE:-$root/kpi/baseline/ci.json}
cases=$((cases + 1))
jq -r --slurpfile cat "$wall_catalogue" '
    .figures[] | . as $b
    | ($cat[0].figures[] | select(.id == $b.id)) as $k
    | ([((($b.value * ($k.tolerance.percent // 0)) + 99) / 100 | floor), ($k.tolerance.absolute // 0)] | max) as $band
    | select(($b.spread | not) or ($b.value - $band) > ($b.spread.min - 1000) or ($b.value + $band) < ($b.spread.max + 1000))
    | "\($b.id): band \($b.value - $band)..\($b.value + $band) ms, its seed \($b.spread.min)..\($b.spread.max) ms in whole seconds"' \
    "$wall_baseline" >"$work/wall.band.out"
[ ! -s "$work/wall.band.out" ] ||
    fail "a ci band excludes values its seed holds at one second of resolution: $(tr '\n' ';' <"$work/wall.band.out")"

# scripts/kpi-ci-span.sh on a stub gh: each run's span from the step after Set up job to the last
# step that ran before the wall step (before the post steps on a run without one), in the lines
# task kpi:seed reads (crates/spindle-kpi/src/baseline.rs:177-201); a run whose cache was not
# restored in full, or whose steps failed before the end, is left out and named.
span=$work/span
mkdir -p "$span/bin" "$span/fixtures"
cat >"$span/bin/gh" <<'EOF'
#!/bin/sh
printf '%s\n' "$*" >>"$GH_CALLS"
for arg; do last=$arg; done
case $last in
*/actions/runs/*/attempts/*/jobs*)
    p=${last#*/actions/runs/}; a=${p#*/attempts/}; f=runs-${p%%/*}-${a%%/*}.json ;;
*/actions/runs/*/jobs*)
    p=${last#*/actions/runs/}; f=runs-${p%%/*}.json ;;
*/actions/jobs/*/logs)
    p=${last#*/actions/jobs/}; f=log-${p%%/*}.txt ;;
*) echo "stub gh: no answer for $*" >&2; exit 1 ;;
esac
[ -f "$GH_FIXTURES/$f" ] || { echo "stub gh: no $f" >&2; exit 1; }
cat "$GH_FIXTURES/$f"
EOF
chmod +x "$span/bin/gh"

# span_fixture <file> <job id> <job name> <step>...: a jobs answer with that job after another
# one, each step "<name>|<conclusion>|<started hh:mm:ss>|<completed hh:mm:ss>" of 2026-11-30.
span_fixture() {
    f=$span/fixtures/$1
    printf '{"total_count":2,"jobs":[{"id":9,"name":"PostgreSQL","steps":[]},{"id":%s,"name":"%s","steps":[' "$2" "$3" >"$f"
    shift 3
    n=0
    for s; do
        n=$((n + 1))
        sn=${s%%|*}; r=${s#*|}; sc=${r%%|*}; r=${r#*|}; ss=${r%%|*}; se=${r#*|}
        [ "$n" -eq 1 ] || printf ',' >>"$f"
        printf '{"number":%s,"name":"%s","status":"completed","conclusion":"%s","started_at":"2026-11-30T%sZ","completed_at":"2026-11-30T%sZ"}' \
            "$n" "$sn" "$sc" "$ss" "$se" >>"$f"
    done
    printf ']}]}\n' >>"$f"
}
hit='2026-11-30T09:00:03.1Z Restored from cache key "v0-rust-check-Linux-X64-a-b" full match: true.'
span_fixture runs-101.json 501 Gate \
    'Set up job|success|09:00:00|09:00:01' "The job's start|success|09:00:01|09:00:01" \
    'Run actions/checkout@x|success|09:00:01|09:00:04' 'Gate|success|09:00:10|09:07:41' \
    'The planning store validates|skipped|09:07:41|09:07:41' "Hold the job's wall time|failure|09:07:41|09:08:30" \
    'Post Run actions/checkout@x|success|09:08:30|09:08:31' 'Complete job|success|09:08:31|09:08:31'
printf '%s\n' "$hit" >"$span/fixtures/log-501.txt"
span_fixture runs-102-2.json 502 'Build documentation' \
    'Set up job|success|10:00:00|10:00:02' "The job's start|success|10:00:02|10:00:02" \
    'Run actions/checkout@x|success|10:00:02|10:00:05' 'Hold the docs figures|success|10:01:20|10:01:30' \
    "Hold the job's wall time|success|10:01:30|10:01:40" 'Upload the exact built site|skipped|10:01:40|10:01:40' \
    'Complete job|success|10:01:40|10:01:41'
printf '%s\n' "$hit" >"$span/fixtures/log-502.txt"
span_fixture runs-103.json 503 Gate \
    'Set up job|success|11:00:00|11:00:01' "The job's start|success|11:00:01|11:00:01" \
    'Gate|success|11:00:10|11:09:00' "Hold the job's wall time|success|11:09:00|11:09:01"
printf '%s\n' '2026-11-30T11:00:03.1Z Restored from cache key "v0-rust-check-Linux-X64-a" full match: false.' >"$span/fixtures/log-503.txt"
span_fixture runs-104.json 504 macOS \
    'Set up job|success|12:00:00|12:00:01' 'Run actions/checkout@x|success|12:00:01|12:00:05' \
    'The in-process test lanes|success|12:02:00|12:04:21' 'Post Run Swatinem/rust-cache@x|success|12:04:21|12:04:50' \
    'Complete job|success|12:04:50|12:04:51'
printf '%s\n' "$hit" >"$span/fixtures/log-504.txt"
span_fixture runs-105.json 505 Gate \
    'Set up job|success|13:00:00|13:00:01' "The job's start|success|13:00:01|13:00:01" \
    'Install go-task|failure|13:00:05|13:00:06' 'Gate|skipped|13:00:06|13:00:06' \
    "Hold the job's wall time|skipped|13:00:06|13:00:06"
printf '%s\n' "$hit" >"$span/fixtures/log-505.txt"

span_run() {
    rm -f "$span/calls"
    if PATH="$span/bin:$PATH" GH_CALLS=$span/calls GH_FIXTURES=$span/fixtures sh "$wall_span" "$@" \
        >"$span/out" 2>"$span/err"; then echo 0; else echo 1; fi
}
cases=$((cases + 1))
if [ ! -f "$wall_span" ]; then
    fail "no $wall_span"
else
    w_status=$(span_run Gate 101)
    [ "$w_status" = 0 ] && [ "$(cat "$span/out")" = "101 460000" ] ||
        fail "kpi-ci-span.sh Gate 101 does not print '101 460000' (the step after Set up job to Gate, the planning step skipped): exit $w_status [$(tr '\n' ';' <"$span/out")] [$(tr '\n' ';' <"$span/err")]"
    cases=$((cases + 1))
    w_status=$(span_run 'Build documentation' 102/2)
    [ "$w_status" = 0 ] && [ "$(cat "$span/out")" = "102/2 88000" ] ||
        fail "kpi-ci-span.sh 'Build documentation' 102/2 does not print '102/2 88000' from attempt 2: exit $w_status [$(tr '\n' ';' <"$span/out")] [$(tr '\n' ';' <"$span/err")]"
    grep -q '/actions/runs/102/attempts/2/jobs' "$span/calls" ||
        fail "kpi-ci-span.sh reads run 102/2 without its attempt: [$(tr '\n' ';' <"$span/calls")]"
    cases=$((cases + 1))
    w_status=$(span_run macOS 104)
    [ "$w_status" = 0 ] && [ "$(cat "$span/out")" = "104 260000" ] ||
        fail "kpi-ci-span.sh macOS 104, a run without the wall step, does not print '104 260000' (to the last step before the post steps): exit $w_status [$(tr '\n' ';' <"$span/out")] [$(tr '\n' ';' <"$span/err")]"
    cases=$((cases + 1))
    w_status=$(span_run Gate 101 103 105)
    [ "$w_status" = 1 ] && [ "$(cat "$span/out")" = "101 460000" ] &&
        grep -q '^kpi-ci-span: 103: .*cache' "$span/err" && grep -q '^kpi-ci-span: 105: .*Install go-task' "$span/err" ||
        fail "kpi-ci-span.sh does not leave out run 103 (no full cache match) and 105 (a step failed), naming each, with exit 1: exit $w_status [$(tr '\n' ';' <"$span/out")] [$(tr '\n' ';' <"$span/err")]"
    cases=$((cases + 1))
    w_status=$(span_run macOS 101)
    [ "$w_status" = 1 ] && [ ! -s "$span/out" ] && grep -q '^kpi-ci-span: 101: ' "$span/err" ||
        fail "kpi-ci-span.sh prints a span for a job the run does not have: exit $w_status [$(tr '\n' ';' <"$span/out")]"
    cases=$((cases + 1))
    w_status=$(span_run Gate)
    [ "$w_status" != 0 ] && [ ! -s "$span/out" ] ||
        fail "kpi-ci-span.sh with no run passes"
fi

# --- adversary, wave 53 (story:kpi-ci-job-figures) ----------------------------------------------

# adv-baseline: kpi/baseline/ci.json holds one entry per variant of spindle.kpi_ci.Figure
# (Acceptance). A variant without one is an `unmatched` violation of the whole lane, so every wall
# step of lane ci fails on a cache hit, the macOS job's too, although its own figure is seeded.
cases=$((cases + 1))
adv_enum=$(jq -r '."$defs"."spindle.kpi_ci.Figure".enum[]' \
    "$root/ess/generated/jsonschema/schema/types/spindle.kpi_ci.Figure.schema.json")
adv_missing=
for adv_id in $adv_enum; do
    jq -e --arg id "$adv_id" 'any(.figures[]; .id == $id)' "$root/kpi/baseline/ci.json" >/dev/null ||
        adv_missing="$adv_missing $adv_id"
done
[ -n "$adv_enum" ] && [ -z "$adv_missing" ] ||
    fail "adv-baseline: kpi/baseline/ci.json has no entry for [$adv_missing ] of spindle.kpi_ci.Figure: unmatched fails every wall step of lane ci"

# adv-end-first: the wall step takes the end time before anything else it runs (D14: "takes the end
# time first"; the compile of spindle-kpi is not part of the figure). A wall step that builds
# spindle-kpi before it reads the clock times the wrong span, and the structure check must refuse it.
for adv in "$pages_ci|Gate|gate|$wall_code|" "$pages_ci|macOS|macos|$wall_code|" \
    "$pages_yml|Build documentation|docs|$wall_docs|$wall_upload"; do
    a_file=${adv%%|*}; a_rest=${adv#*|}
    a_job=${a_rest%%|*}; a_rest=${a_rest#*|}
    a_fig=${a_rest%%|*}; a_rest=${a_rest#*|}
    a_if=${a_rest%%|*}; a_after=${a_rest#*|}
    cases=$((cases + 1))
    wall_edit "$a_file" "$a_job" '
        job && $0 == "          ended=$(date +%s)" { print "          cargo build -q --locked -p spindle-kpi" }
        { print }' >"$work/adv.stub.yml"
    if cmp -s "$work/adv.stub.yml" "$a_file"; then
        fail "adv-end-first: the stub of $a_job changes nothing"
        continue
    fi
    wall_departures "$work/adv.stub.yml" "$a_job" "$a_fig" "$a_if" "$a_after" >"$work/adv.out"
    [ -s "$work/adv.out" ] ||
        fail "adv-end-first: $a_job's wall step that builds spindle-kpi before it takes the end time is not refused"
done

# adv-docs-upload: on a Build documentation run without the wall step (a main push before this
# story), the span ends before "Upload the exact built site" (D2: "in Build documentation, before
# Upload"), not at the post steps: from 10:00:02 to the end of Hold the docs figures, 10:01:30.
cases=$((cases + 1))
span_fixture runs-601.json 601 'Build documentation' \
    'Set up job|success|10:00:00|10:00:02' 'Run actions/checkout@x|success|10:00:02|10:00:05' \
    'Hold the docs figures|success|10:01:20|10:01:30' 'Upload the exact built site|success|10:01:30|10:01:50' \
    'Post Run actions/checkout@x|success|10:01:50|10:01:51' 'Complete job|success|10:01:51|10:01:52'
printf '%s\n' "$hit" >"$span/fixtures/log-601.txt"
a_status=$(span_run 'Build documentation' 601)
[ "$a_status" = 0 ] && [ "$(cat "$span/out")" = "601 88000" ] ||
    fail "adv-docs-upload: kpi-ci-span.sh 'Build documentation' 601 does not print '601 88000' (the span before Upload): exit $a_status [$(tr '\n' ';' <"$span/out")] [$(tr '\n' ';' <"$span/err")]"

rm -rf "$work"
if [ "$failures" -ne 0 ]; then
    echo "gate-scripts-adversary: $failures of $cases case(s) failed" >&2
    exit 1
fi
echo "gate-scripts-adversary: $cases cases passed"
