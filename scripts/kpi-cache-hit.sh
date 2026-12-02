#!/bin/sh
# The Rust cache rule of a key figure measured inside task check: on CI (GITHUB_ACTIONS=true) the
# figure is held only when the job's Swatinem/rust-cache step restored the cache by its exact key,
# KPI_CACHE_HIT=true (the step's cache-hit output); a cold cache times a build from nothing, not the
# change. Off CI the figure is held as always. The wall steps of ci.yml and pages.yml hold the same
# rule in their own run text.
#
#   sh scripts/kpi-cache-hit.sh run <figure> <command>...
#       runs the command (the figure's record); on a miss prints
#       "kpi: <figure>: not held: cache miss, the Rust cache was not restored by its exact key"
#       instead and exits 0
#   sh scripts/kpi-cache-hit.sh not-held <figure>
#       prints "--not-held <figure>" on a miss, for spindle-kpi check; else nothing
#
# POSIX sh.
set -eu

usage() {
    echo "usage: sh scripts/kpi-cache-hit.sh run <figure> <command>... | not-held <figure>" >&2
    exit 2
}

[ "$#" -ge 2 ] || usage
mode=$1
figure=$2
shift 2

miss() {
    [ "${GITHUB_ACTIONS:-}" = true ] && [ "${KPI_CACHE_HIT:-}" != true ]
}

case $mode in
run)
    [ "$#" -ge 1 ] || usage
    if miss; then
        echo "kpi: $figure: not held: cache miss, the Rust cache was not restored by its exact key"
        exit 0
    fi
    exec "$@"
    ;;
not-held)
    [ "$#" -eq 0 ] || usage
    if miss; then
        echo "--not-held $figure"
    fi
    ;;
*) usage ;;
esac
