#!/bin/sh
# No script passes echo a backslash (story:ci-downloads-retry-every-error):
#
#   check-echo.sh check [<root>]   fails naming path:line for each echo command in a
#                                  <root>/scripts/*.sh (tests and this script included) that one of
#                                  its arguments, after the shell removed the quotes, holds a
#                                  backslash
#   check-echo.sh test             runs this check on copies of this tree with one fault each under
#                                  target/check-echo/<case>/, and expects each refused naming its
#                                  path:line, and the tree and the forms that reach echo without a
#                                  backslash passed
#
# The forge's /bin/sh is dash, whose echo reads escapes (\047 is a quote, \n a newline, \c ends
# the output); this host's is bash, whose echo prints them as they are. A script that passes echo
# a backslash so writes other text on the forge than on this host: the gate passed here and the
# forge failed on a shim the fetch test wrote with echo. printf '%s\n' writes the same text on
# both.
#
# The lines are read by scripts/shell-commands.awk as POSIX sh: inside '...' a backslash reaches
# echo; inside "..." it does unless it stands before $ ` " or \; outside quotes it does only as \\.
set -eu

reader=$(cd "$(dirname "$0")" && pwd)/shell-commands.awk

# scan <file>...: prints "<file>:<line>: ..." for each echo with a backslash in its arguments,
# then one line "echoes <n>". Exits 1 when it printed a finding.
scan() {
    awk "$(cat "$reader")"'
        function judge(   j, o) {
            j = command_word()
            if (!j || word[lv, j] != "echo") return
            echoes++
            for (o = j + 1; o <= nw[lv]; o++) {
                if (index(word[lv, o], "\\") > 0) {
                    print FILENAME ":" FNR ": echo gets a backslash in " word[lv, o]
                    found = 1
                    return
                }
            }
        }
        END {
            print "echoes " (echoes + 0)
            exit found ? 1 : 0
        }
    ' "$@"
}

# files <root>: the files the check reads, relative to <root>, one per line.
files() {
    (
        cd "$1"
        for file in scripts/*.sh; do
            [ -f "$file" ] && echo "$file"
        done
    )
}

check() {
    root=$1
    list=$(files "$root")
    if [ -z "$list" ]; then
        echo "check-echo: $root holds no script" >&2
        return 1
    fi
    # The file names hold no blank: one word each.
    # shellcheck disable=SC2086
    out=$(cd "$root" && scan $list) && status=0 || status=$?
    summary=$(printf '%s\n' "$out" | tail -n 1)
    if [ "$status" -ne 0 ]; then
        printf '%s\n' "$out" | sed '$d' | sed 's/^/check-echo: /' >&2
        printf '%s\n' "check-echo: dash's echo reads the escapes bash's echo prints; write that text with printf '%s\\n'" >&2
        return 1
    fi
    echo "check-echo: $(echo "$summary" | cut -d ' ' -f 2) echo commands in $(printf '%s\n' "$list" | wc -l | tr -d ' ') scripts get no backslash"
}

# --- test mode ------------------------------------------------------------------------------------

# copy <case>: a root under the work directory with the scripts the check reads, and nothing else.
copy() {
    mkdir -p "$work/$1/scripts"
    files "$here" | while IFS= read -r file; do
        cp "$here/$file" "$work/$1/$file"
    done
}

# appended <case> <line>...: a copy with those lines added at the end of scripts/within.sh.
appended() {
    name=$1
    shift
    cases=$((cases + 1))
    copy "$name"
    for text in "$@"; do
        printf '%s\n' "$text" >>"$work/$name/scripts/within.sh"
    done
}

# refused <case> <line>...: the copy with each line added is refused naming each added line.
refused() {
    name=$1
    shift
    n=$(wc -l <"$here/scripts/within.sh" | tr -d ' ')
    appended "$name" "$@"
    if check "$work/$name" >"$work/$name.out" 2>&1; then
        echo "check-echo: FAIL: case $name: the check passed: $(cat "$work/$name.out")" >&2
        failures=$((failures + 1))
        return
    fi
    for text in "$@"; do
        n=$((n + 1))
        if ! grep -q -F -e "check-echo: scripts/within.sh:$n: " "$work/$name.out"; then
            echo "check-echo: FAIL: case $name: the refusal does not name scripts/within.sh:$n ($text): $(cat "$work/$name.out")" >&2
            failures=$((failures + 1))
        fi
    done
}

# echoes <case>: the count of echo commands the check read in a copy that passed.
echoes() {
    sed -n 's/^check-echo: \([0-9][0-9]*\) echo commands .*/\1/p' "$work/$1.out"
}

if [ "${1:-}" = test ]; then
    here=$(cd "$(dirname "$0")/.." && pwd)
    work=$here/target/check-echo
    rm -rf "$work"
    mkdir -p "$work"
    failures=0
    cases=0
    # The lines name the command from a variable, so no line of this file passes echo a backslash.
    e=echo

    refused adversary_a_backslash_in_single_quotes_is_refused "$e 'Couldn\\047t open file'"
    refused adversary_a_backslash_in_double_quotes_is_refused "$e \"a\\nb\""
    refused adversary_an_escaped_backslash_outside_quotes_is_refused "$e a\\\\b"
    refused adversary_an_echo_in_a_command_substitution_is_refused "x=\$($e 'a\\tb')"
    refused adversary_an_echo_after_a_shell_word_is_refused "if true; then $e '\\c'; fi"
    refused adversary_an_echo_writing_a_shim_is_refused \
        "$e 'awk '\\''{ sub(/^\\* /, \"x\") }'\\'''"

    # The forms whose arguments reach echo without a backslash pass, and each is read.
    cases=$((cases + 1))
    copy the_tree_passes
    if ! check "$work/the_tree_passes" >"$work/the_tree_passes.out" 2>&1; then
        echo "check-echo: FAIL: case the_tree_passes: the unchanged copy is refused: $(cat "$work/the_tree_passes.out")" >&2
        failures=$((failures + 1))
    fi
    name=the_forms_without_a_backslash_pass
    appended "$name" \
        "$e \"a\\\$b\"" \
        "$e \"say \\\"hi\\\"\"" \
        "$e a\\ b" \
        "$e 'plain'" \
        "printf '%s\\n' 'a\\b'" \
        "# $e 'a\\n'"
    if ! check "$work/$name" >"$work/$name.out" 2>&1; then
        echo "check-echo: FAIL: case $name: refused: $(cat "$work/$name.out")" >&2
        failures=$((failures + 1))
    elif [ "$(echoes "$name")" != "$(($(echoes the_tree_passes) + 4))" ]; then
        echo "check-echo: FAIL: case $name: the check did not read the four added echo commands ($(echoes "$name") against $(echoes the_tree_passes))" >&2
        failures=$((failures + 1))
    fi

    if [ "$failures" -ne 0 ]; then
        echo "check-echo: $failures of $cases case(s) failed" >&2
        exit 1
    fi
    rm -rf "$work"
    echo "check-echo: $cases cases passed"
    exit 0
fi

if [ "${1:-}" = check ]; then
    check "${2:-$(cd "$(dirname "$0")/.." && pwd)}"
    exit
fi
echo "usage: check-echo.sh check [<root>] | test" >&2
exit 2
