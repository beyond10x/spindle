#!/bin/sh
# Adversarial cases for the key-figure declaration (story:kpi-catalogue-specified, wave 47 unit U3).
# POSIX sh and jq; run as `sh scripts/kpi-catalogue.adversary-test.sh [<task executable>]`.
#
# table   the story's table under Figures (37 ids with lane, job, unit, better, kind and tolerance)
#         against the enum of each generated spindle.kpi_<lane>.Figure schema and each
#         ess/kpi/<lane>.json, on this tree
# fixture check:every_fixture_answer_validates_against_its_schema on copies of this tree's Taskfile.yml
#         and ess/: a stub ess/kpi/stub.json, a kpi/baseline/<lane>.json that does or does not
#         validate, a catalogue whose ids differ from its lane enum (an id no enum holds, a missing
#         variant, an entry in another lane's file, a duplicate), and a fixture in ess/fixtures/kpi/
#         that no pattern of the loop names
# refuse  check:the_kpi_fixtures_refuse_what_they_must on copies: an invalid fixture that validates,
#         and one refused at another pointer than its .refused names
# drift   the drift check's spindle-kpi-api line on a copy of the crate with a hand edit to types.rs
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
task_exe=${1:-task}
work=$root/target/kpi-catalogue-adversary
rm -rf "$work"
mkdir -p "$work"

failures=0
cases=0
lanes="runtime test build ci artefact docs"
schemas=ess/generated/jsonschema/schema/types

fail() {
    echo "kpi-catalogue-adversary: FAIL: $*" >&2
    failures=$((failures + 1))
}

# --- table ------------------------------------------------------------------------------------

# One line per figure of the story's table: lane id job unit better kind tolerance. A tolerance
# `0` is a band of zero (`absolute: 0` or `percent: 0`), `pN` is `percent: N`, `empty` is `{}`.
cat >"$work/table" <<'EOF'
runtime runtime.rally.commands gate count lower exact 0
runtime runtime.rally.store_rows gate count lower exact 0
runtime runtime.rally.store_bytes gate bytes lower exact 0
runtime runtime.rally.host_turns gate count lower exact 0
runtime runtime.rally.envelopes gate count lower exact 0
runtime runtime.rally.envelope_bytes gate bytes lower exact 0
runtime runtime.rally.allocations gate count lower exact 0
runtime runtime.rally.store_calls gate count lower exact 0
runtime runtime.notes.commands gate count lower exact 0
runtime runtime.notes.store_rows gate count lower exact 0
runtime runtime.notes.store_bytes gate bytes lower exact 0
runtime runtime.notes.host_turns gate count lower exact 0
runtime runtime.notes.allocations gate count lower exact 0
runtime runtime.notes.store_calls gate count lower exact 0
runtime runtime.bulk_write.log_calls gate count lower exact 0
test test.workspace.tests gate count higher exact 0
test test.workspace.skipped gate count lower exact 0
test test.workspace.step_ms gate ms lower sampled p25
test test.workspace.slowest_ms gate ms lower sampled empty
test test.postgres.run_ms postgres ms lower sampled p25
build build.gate.test_build_ms gate ms lower sampled p45
build build.lock.packages gate count lower exact 0
build build.lock.duplicates gate count lower exact 0
ci ci.gate.wall_ms gate ms lower sampled p20
ci ci.macos.wall_ms macos ms lower sampled empty
ci ci.docs.wall_ms docs ms lower sampled p37
artefact artefact.release.x86_64-unknown-linux-gnu.published_binary_bytes release bytes lower exact p1
artefact artefact.release.aarch64-unknown-linux-gnu.published_binary_bytes release bytes lower exact p1
artefact artefact.release.x86_64-unknown-linux-musl.published_binary_bytes release bytes lower exact p1
artefact artefact.release.aarch64-apple-darwin.published_binary_bytes release bytes lower exact p1
artefact artefact.release.x86_64-apple-darwin.published_binary_bytes release bytes lower exact p1
artefact artefact.release.ui.dist_bytes release bytes lower exact p1
artefact artefact.release.ui.panel_bytes release bytes lower exact p1
artefact artefact.release.image.linux-amd64.bytes release-image bytes lower exact p1
artefact artefact.release.image.linux-arm64.bytes release-image bytes lower exact p1
docs docs.page_check_ms docs ms lower sampled empty
docs docs.build_ms docs ms lower sampled empty
EOF

# The catalogue of a lane as table lines, the tolerance normalised as in the table.
catalogue_lines() {
    jq -r '.figures[] | [.lane, .id, .job, .unit, .better, .kind,
        (.tolerance as $t
         | if ($t | length) == 0 then "empty"
           elif ([$t[]] | all(. == 0)) then "0"
           elif ($t | has("percent")) and ($t | has("absolute") | not) then "p\($t.percent)"
           elif ($t | has("absolute")) and ($t | has("percent") | not) then "a\($t.absolute)"
           else "p\($t.percent)a\($t.absolute)" end)] | join(" ")' "$1"
}

cases=$((cases + 1))
n=$(wc -l <"$work/table" | tr -d ' ')
[ "$n" -eq 37 ] || fail "table: the story's table has 37 figures, this script holds $n"
for lane in $lanes; do
    schema=$root/$schemas/spindle.kpi_$lane.Figure.schema.json
    catalogue=$root/ess/kpi/$lane.json
    grep "^$lane " "$work/table" | sort >"$work/table.$lane"
    cut -d' ' -f2 "$work/table.$lane" >"$work/ids.$lane"
    jq -r '.["$defs"][].enum[]' "$schema" | sort >"$work/enum.$lane"
    if ! cmp -s "$work/ids.$lane" "$work/enum.$lane"; then
        fail "table: the enum of spindle.kpi_$lane.Figure is not the table's ids of lane $lane:"
        diff "$work/ids.$lane" "$work/enum.$lane" >&2 || true
    fi
    [ "$(jq -r .lane "$catalogue")" = "$lane" ] || fail "table: ess/kpi/$lane.json names lane $(jq -r .lane "$catalogue")"
    catalogue_lines "$catalogue" | sort >"$work/catalogue.$lane"
    if ! cmp -s "$work/table.$lane" "$work/catalogue.$lane"; then
        fail "table: ess/kpi/$lane.json is not the table's lane $lane:"
        diff "$work/table.$lane" "$work/catalogue.$lane" >&2 || true
    fi
done
for f in "$root"/ess/kpi/*.json; do
    name=${f##*/}
    case " $lanes " in *" ${name%.json} "*) ;; *) fail "table: ess/kpi/$name is no lane's catalogue" ;; esac
done
echo "kpi-catalogue-adversary: table: $n figures checked"

# --- copies -----------------------------------------------------------------------------------

# copy <name>: a root under the work directory with this tree's Taskfile.yml and ess/.
copy() {
    mkdir -p "$work/$1"
    cp "$root/Taskfile.yml" "$work/$1/Taskfile.yml"
    cp -R "$root/ess" "$work/$1/ess"
    echo "$work/$1"
}

# run_task <copy> <task>: runs the task in the copy, output in <copy>/out, status echoed.
run_task() {
    if (cd "$1" && "$task_exe" "$2") >"$1/out" 2>&1; then echo 0; else echo 1; fi
}

# must_fail <case> <copy> <task> <text>: the task fails and its output names <text>.
must_fail() {
    cases=$((cases + 1))
    status=$(run_task "$2" "$3")
    if [ "$status" -eq 0 ]; then
        fail "$1: $3 passes; it must fail (output: $2/out)"
    elif ! grep -qF -- "$4" "$2/out"; then
        fail "$1: $3 fails without naming $4 (output: $2/out)"
    else
        echo "kpi-catalogue-adversary: $1: refused"
    fi
}

must_pass() {
    cases=$((cases + 1))
    status=$(run_task "$2" "$3")
    if [ "$status" -ne 0 ]; then
        fail "$1: $3 fails; it must pass (output: $2/out)"
        tail -n 3 "$2/out" | sed "s/^/    /" >&2
    else
        echo "kpi-catalogue-adversary: $1: passes"
    fi
}

# edit <file> <jq filter>: rewrites a JSON file through jq.
edit() {
    jq "$2" "$1" >"$1.new"
    mv "$1.new" "$1"
}

fixtures=check:every_fixture_answer_validates_against_its_schema
refuse=check:the_kpi_fixtures_refuse_what_they_must

# --- fixture ----------------------------------------------------------------------------------

c=$(copy stub-catalogue)
echo '{"name": "stub"}' >"$c/ess/kpi/stub.json"
must_fail stub-catalogue "$c" "$fixtures" ess/kpi/stub.json

c=$(copy baseline-not-integer)
mkdir -p "$c/kpi/baseline"
echo '{"lane": "test", "figures": [{"id": "test.workspace.tests", "value": 1.5}]}' >"$c/kpi/baseline/test.json"
must_fail baseline-not-integer "$c" "$fixtures" kpi/baseline/test.json

c=$(copy baseline-valid)
mkdir -p "$c/kpi/baseline"
cp "$root/ess/fixtures/kpi/baseline-test.json" "$c/kpi/baseline/test.json"
must_pass baseline-valid "$c" "$fixtures"

# A catalogue entry whose id no lane enum holds (the copy of an entry under a new id).
c=$(copy id-no-enum-holds)
edit "$c/ess/kpi/test.json" '.figures += [.figures[0] | .id = "test.workspace.flaky"]'
must_fail id-no-enum-holds "$c" "$fixtures" test.workspace.flaky

# A variant of spindle.kpi_build.Figure without its catalogue entry.
c=$(copy variant-without-entry)
edit "$c/ess/kpi/build.json" '.figures |= map(select(.id != "build.lock.duplicates"))'
must_fail variant-without-entry "$c" "$fixtures" build.lock.duplicates

# The entry of build.lock.packages moved from ess/kpi/build.json into ess/kpi/test.json.
c=$(copy entry-in-another-lane)
jq '.figures[] | select(.id == "build.lock.packages")' "$root/ess/kpi/build.json" >"$work/moved.json"
edit "$c/ess/kpi/build.json" '.figures |= map(select(.id != "build.lock.packages"))'
jq --slurpfile moved "$work/moved.json" '.figures += $moved' "$c/ess/kpi/test.json" >"$c/ess/kpi/test.json.new"
mv "$c/ess/kpi/test.json.new" "$c/ess/kpi/test.json"
must_fail entry-in-another-lane "$c" "$fixtures" build.lock.packages

# One figure declared twice in its catalogue, with two different jobs.
c=$(copy duplicate-entry)
edit "$c/ess/kpi/ci.json" '.figures += [.figures[0] | .job = "docs"]'
must_fail duplicate-entry "$c" "$fixtures" ci.gate.wall_ms

# A fixture in ess/fixtures/kpi/ that does not validate, named by no pattern of the loop.
c=$(copy fixture-no-pattern-names)
echo '{"lane": "test", "figures": [{"id": "test.workspace.tests", "value": "many"}]}' >"$c/ess/fixtures/kpi/baseline.json"
must_fail fixture-no-pattern-names "$c" "$fixtures" ess/fixtures/kpi/baseline.json

# --- refuse -----------------------------------------------------------------------------------

c=$(copy invalid-that-validates)
cp "$root/ess/fixtures/kpi/measurement.json" "$c/ess/fixtures/kpi/invalid/measurement-valid.json"
echo /value >"$c/ess/fixtures/kpi/invalid/measurement-valid.refused"
must_fail invalid-that-validates "$c" "$refuse" measurement-valid.json

c=$(copy refused-elsewhere)
echo /figures/0/job >"$c/ess/fixtures/kpi/invalid/catalogue-unknown-better.refused"
must_fail refused-elsewhere "$c" "$refuse" catalogue-unknown-better.json

# --- one task process -------------------------------------------------------------------------

# `task check` calls the fixture check and then the refusal check in one task process (Taskfile.yml
# `check:`, `- task:` entries). A copy whose Taskfile gains one task calling the two the same way
# must pass on this tree's unchanged ess/.
c=$(copy one-task-process)
printf '%s\n' '' '  adversary:fixture-then-refuse:' '    cmds:' \
    "      - task: $fixtures" "      - task: $refuse" >>"$c/Taskfile.yml"
must_pass one-task-process "$c" adversary:fixture-then-refuse

# --- drift ------------------------------------------------------------------------------------

cases=$((cases + 1))
mkdir -p "$work/drift"
cp -R "$root/crates/spindle-kpi-api" "$work/drift/spindle-kpi-api"
echo 'pub struct HandEdit;' >>"$work/drift/spindle-kpi-api/types.rs"
roots=$(sed -n 's/^  KPI_ROOTS: //p' "$root/Taskfile.yml")
[ -n "$roots" ] || fail "drift: Taskfile.yml holds no KPI_ROOTS"
# shellcheck disable=SC2086
if (cd "$root" && ess generate types --path ess --target rust --package spindle-kpi-api --names short $roots --out "$work/drift/spindle-kpi-api" --check) >"$work/drift/out" 2>&1; then
    fail "drift: a hand edit to spindle-kpi-api/types.rs passes the drift check"
else
    echo "kpi-catalogue-adversary: drift: refused"
fi

if [ "$failures" -ne 0 ]; then
    echo "kpi-catalogue-adversary: $failures of $cases case(s) failed; the outputs are in $work" >&2
    exit 1
fi
rm -rf "$work"
echo "kpi-catalogue-adversary: $cases cases passed"
