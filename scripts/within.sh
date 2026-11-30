#!/bin/sh
# within.sh <seconds> <command> [<argument>...]
#
# Runs the command, prints its wall time against the bound, and exits non-zero when the command
# fails (with its status) or runs longer than the bound (with 124). The command is not stopped at
# the bound: it ends on its own, so its output stays whole, and the step still fails. With
# WITHIN_RECORD=<file> set it also writes the wall time in milliseconds, one integer, into <file>.
# The bound `none` only times and records: it fails on the command's own status alone, for a
# command whose wall time includes a wait it does not own, such as a build queued for a slot.
set -eu

if [ "$#" -lt 2 ]; then
    echo "usage: within.sh <seconds>|none <command> [<argument>...]" >&2
    exit 2
fi
bound=$1
shift
case $bound in
    none) ;;
    '' | *[!0-9]*)
        echo "within: the bound '$bound' is not a whole number of seconds" >&2
        exit 2
        ;;
esac

now() {
    t=$(date +%s%N)
    case $t in
        *N) echo "$(date +%s)000000000" ;;
        *) echo "$t" ;;
    esac
}

start=$(now)
status=0
"$@" || status=$?
end=$(now)

elapsed_ms=$(((end - start) / 1000000))
elapsed=$(printf '%d.%03d' $((elapsed_ms / 1000)) $((elapsed_ms % 1000)))

# The wall time for `spindle-kpi record <id> --from-file`: one integer of milliseconds, no JSON.
if [ -n "${WITHIN_RECORD:-}" ]; then
    mkdir -p "$(dirname "$WITHIN_RECORD")"
    echo "$elapsed_ms" >"$WITHIN_RECORD"
fi

if [ "$bound" = none ]; then
    if [ "$status" -ne 0 ]; then
        echo "within: $elapsed s, no bound, the command failed with status $status: $*" >&2
        exit "$status"
    fi
    echo "within: $elapsed s, no bound: $*"
    exit 0
fi
if [ "$status" -ne 0 ]; then
    echo "within: $elapsed s of $bound s, the command failed with status $status: $*" >&2
    exit "$status"
fi
if [ "$elapsed_ms" -gt $((bound * 1000)) ]; then
    echo "within: $elapsed s, over the bound of $bound s: $*" >&2
    exit 124
fi
echo "within: $elapsed s of $bound s: $*"
