#!/bin/sh
# The span a CI wall figure measures (story:kpi-ci-job-figures, D1 and D12), read from the step
# times of the jobs API, for `task kpi:seed`. POSIX sh, gh and jq.
#
#   sh scripts/kpi-ci-span.sh <job name> <run>[/<attempt>]... >runs
#
# For each run it reads the job of that name (`Gate`, `macOS`, `Build documentation`) of the run,
# or of the given attempt, and prints `<run>[/<attempt>] <ms>`, the line `task kpi:seed RUNS=<file>`
# reads (crates/spindle-kpi/src/baseline.rs:177-201): from the start of the first step after "Set
# up job" (the step "The job's start") to the end of the last step that ran before the step "Hold
# the job's wall time"; in a run without that step, before "Upload the exact built site" (D2) or else
# before the first post step. Whole seconds, as the API gives them.
#
# A run is left out, and named on stderr, when the job is not found, when its log has no
# Swatinem/rust-cache line `full match: true` (the wall step holds only a run that restored its
# cache by the exact key, D11), or when a step up to the end did not succeed. Exit 1 when any run
# is left out, 2 on a usage error. KPI_CI_REPO names the repository (default: the current one).
set -u

if [ "$#" -lt 2 ]; then
    echo "usage: sh scripts/kpi-ci-span.sh <job name> <run>[/<attempt>]..." >&2
    exit 2
fi
job=$1
shift
here='{owner}/{repo}'
repo=${KPI_CI_REPO:-$here}
left=0

leave() {
    echo "kpi-ci-span: $1: $2" >&2
    left=1
}

for run in "$@"; do
    case $run in
    *[!0-9/]* | /* | */ | */*/*)
        leave "$run" "not <run> or <run>/<attempt>"
        continue
        ;;
    */*) path="repos/$repo/actions/runs/${run%/*}/attempts/${run#*/}/jobs?per_page=100" ;;
    *) path="repos/$repo/actions/runs/$run/jobs?per_page=100" ;;
    esac
    if ! jobs=$(gh api "$path"); then
        leave "$run" "gh api $path failed"
        continue
    fi
    span=$(printf '%s\n' "$jobs" | jq -r --arg job "$job" --arg wall "Hold the job's wall time" '
        def t: sub("\\.[0-9]+"; "") | fromdateiso8601;
        [.jobs[] | select(.name == $job)] as $found
        | if ($found | length) != 1 then "no \($found | length) job(s) named \($job), want one"
          else $found[0] as $j
          | ($j.steps | sort_by(.number)) as $s
          | ($s | map(.name) | index("Set up job")) as $setup
          | ($s | map(.name) | index($wall)) as $w
          | ($s | map(.name | test("^Post |^Complete job$")) | index(true)) as $post
          | ($s | map(.name) | index("Upload the exact built site")) as $upload
          | (if $w != null then $w elif $upload != null then $upload elif $post != null then $post else ($s | length) end) as $stop
          | if $setup == null then "no step Set up job"
            else $s[$setup + 1:$stop] as $span
            | [$span[] | select(.conclusion != "skipped")] as $ran
            | [$ran[] | select(.conclusion != "success")] as $bad
            | if ($ran | length) == 0 then "no step ran before \(if $w != null then $wall else "the post steps" end)"
              elif ($bad | length) > 0 then "the step \($bad[0].name) is \($bad[0].conclusion)"
              else "ok \($j.id) \((($ran[-1].completed_at | t) - ($span[0].started_at | t)) * 1000)"
              end
            end
          end') || {
        leave "$run" "jq could not read the jobs of $path"
        continue
    }
    case $span in
    "ok "*) ;;
    *)
        leave "$run" "$span"
        continue
        ;;
    esac
    rest=${span#ok }
    id=${rest%% *}
    ms=${rest#* }
    if ! gh api --allow-escape-sequences "repos/$repo/actions/jobs/$id/logs" | grep -a -q 'full match: true'; then
        leave "$run" "job $id restored no Rust cache by its exact key (no rust-cache line 'full match: true' in its log)"
        continue
    fi
    printf '%s %s\n' "$run" "$ms"
done
exit "$left"
