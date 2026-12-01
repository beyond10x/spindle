#!/bin/sh
# Every download retries on any error (story:ci-downloads-retry-every-error):
#
#   check-downloads.sh check [<root>]   fails naming path:line for each curl invocation in
#                                       <root>/.github/workflows/*.yml (and *.yaml) or a
#                                       <root>/scripts/*.sh that is not a test (*.test.sh,
#                                       *adversary*) and not this script, that lacks on its own
#                                       line one of --fail, --retry 5, --retry-all-errors and
#                                       --retry-max-time 120, or that names --retry or
#                                       --retry-max-time with another value
#   check-downloads.sh test             runs this check on copies of this tree with one fault
#                                       each under target/check-downloads/<case>/, and expects
#                                       each refused naming its path:line and the tree passed
#
# curl's --retry alone retries only a timeout and HTTP 408, 429, 500, 502, 503 and 504; a host
# that answers 618, or a missing file:// source, ends the transfer at once. --retry-all-errors
# retries every error, and --retry-max-time 120 starts no retry after 120 s.
#
# Each line is read as shell, on its own: quotes are removed, an unquoted # that starts a word
# starts a comment, and the line is cut into commands at an unquoted ;, |, ||, &, && (not the &
# of >&2 or &>), at $( ... ), ` ... `, and at a ( ... ) that starts a command. A command
# invokes curl when its first word, after these leading words, is curl or a path ending in
# /curl:
#   - the shell words if ! then else elif do while until time exec command { and a step's run:
#     (or - run:) in a workflow;
#   - assignments NAME=value;
#   - sudo, env, nice, nohup, stdbuf, xargs and timeout, with their options (and timeout's
#     duration).
# Each invocation carries, among its own words on that line, --fail, --retry 5,
# --retry-all-errors and --retry-max-time 120: flags on a continuation line are not read, nor
# the flags of another command on the same line.
# Exempt: a probe whose own words hold --write-out '%{http_code}' and --max-time <seconds>, which
# judges the status itself.
set -eu

flags='--fail --retry 5 --retry-all-errors --retry-max-time 120'

# scan <file>...: prints "<file>:<line>: <what is wrong>" for each invocation that lacks the flag
# set, then one line "invocations <n> probes <n>". Exits 1 when it printed a finding.
scan() {
    awk -v tool=curl '
        BEGIN {
            sq = sprintf("%c", 39)
            split("if ! then else elif do while until time exec command { run:", k, " ")
            for (i in k) keyword[k[i]] = 1
            split("sudo env nice nohup stdbuf xargs timeout", k, " ")
            for (i in k) runner[k[i]] = 1
            split("sudo:-u sudo:-g sudo:-C sudo:-D sudo:-h sudo:-p sudo:-r sudo:-t sudo:-U env:-u env:-C env:-S nice:-n stdbuf:-i stdbuf:-o stdbuf:-e timeout:-s timeout:-k xargs:-I xargs:-n xargs:-P xargs:-L xargs:-d xargs:-s xargs:-E xargs:-a", k, " ")
            for (i in k) takes[k[i]] = 1
        }
        function add(c) { cur[lv] = cur[lv] c; inword[lv] = 1 }
        function endword() {
            if (inword[lv]) { nw[lv]++; word[lv, nw[lv]] = cur[lv] }
            cur[lv] = ""; inword[lv] = 0
        }
        function endcmd() { endword(); judge(); nw[lv] = 0 }
        function push(o) {
            lv++; opener[lv] = o; mode[lv] = "n"; nw[lv] = 0; cur[lv] = ""; inword[lv] = 0
        }
        function pop() { endcmd(); lv--; add("_") }
        # Only shell words so far: a ( here starts a subshell.
        function at_start(   j) {
            if (inword[lv]) return 0
            for (j = 1; j <= nw[lv]; j++) if (!(word[lv, j] in keyword)) return 0
            return 1
        }
        function judge(   j, n, w, o, fail, retry, all, maxtime, probe_time, probe_out, bad, missing, what) {
            n = nw[lv]
            j = 1
            while (j <= n) {
                w = word[lv, j]
                if (w in keyword) { j++; continue }
                if (w == "-" && word[lv, j + 1] == "run:") { j += 2; continue }
                if (w ~ /^[A-Za-z_][A-Za-z0-9_]*=/) { j++; continue }
                if (w in runner) {
                    j++
                    while (j <= n && word[lv, j] ~ /^-/) {
                        if ((w ":" word[lv, j]) in takes) j++
                        j++
                    }
                    if (w == "timeout" && j <= n) j++
                    continue
                }
                break
            }
            if (j > n) return
            w = word[lv, j]
            sub(/.*\//, "", w)
            if (w != tool) return
            fail = 0; retry = ""; all = 0; maxtime = ""; probe_time = 0; probe_out = 0; bad = ""
            for (o = j + 1; o <= n; o++) {
                w = word[lv, o]
                if (w == "--fail") fail = 1
                if (w == "--retry-all-errors") all = 1
                if (w == "--retry") {
                    if (word[lv, o + 1] == "5") retry = "5"
                    else bad = bad " --retry " word[lv, o + 1] ","
                }
                if (w == "--retry-max-time") {
                    if (word[lv, o + 1] == "120") maxtime = "120"
                    else bad = bad " --retry-max-time " word[lv, o + 1] ","
                }
                if (w == "--max-time" && word[lv, o + 1] ~ /^[0-9]+$/) probe_time = 1
                if (w == "--write-out" && word[lv, o + 1] == "%{http_code}") probe_out = 1
            }
            if (probe_time && probe_out) { probes++; return }
            invocations++
            missing = ""
            if (!fail) missing = missing " --fail"
            if (retry == "") missing = missing " --retry 5"
            if (!all) missing = missing " --retry-all-errors"
            if (maxtime == "") missing = missing " --retry-max-time 120"
            if (missing != "" || bad != "") {
                what = ""
                if (missing != "") what = "lacks" missing
                if (bad != "") { sub(/,$/, "", bad); what = what (what == "" ? "" : "; ") "names" bad }
                print FILENAME ":" FNR ": this " tool " " what
                found = 1
            }
        }
        {
            lv = 0; opener[0] = ""; mode[0] = "n"; nw[0] = 0; cur[0] = ""; inword[0] = 0
            line = $0
            L = length(line)
            i = 1
            while (i <= L) {
                c = substr(line, i, 1)
                d = substr(line, i + 1, 1)
                if (mode[lv] == "d") {
                    if (c == "\\") { add(d); i += 2; continue }
                    if (c == "\"") { mode[lv] = "n"; i++; continue }
                    if (c == "$" && d == "(") { add("$"); push(")"); i += 2; continue }
                    if (c == "`") { if (opener[lv] == "`") pop(); else push("`"); i++; continue }
                    add(c); i++; continue
                }
                if (c == "\\") { if (i < L) add(d); i += 2; continue }
                if (c == sq) {
                    rest = substr(line, i + 1)
                    e = index(rest, sq)
                    if (e == 0) { add(rest); i = L + 1; continue }
                    add(substr(rest, 1, e - 1)); i += e + 1; continue
                }
                if (c == "\"") { mode[lv] = "d"; inword[lv] = 1; i++; continue }
                if (c == "#" && !inword[lv]) break
                if (c == " " || c == "\t") { endword(); i++; continue }
                if (c == "$" && d == "(") { add("$"); push(")"); i += 2; continue }
                if (c == "(" && at_start()) { push(")"); i++; continue }
                if (c == ")") { if (lv > 0 && opener[lv] == ")") pop(); else endcmd(); i++; continue }
                if (c == "`") { if (opener[lv] == "`") pop(); else push("`"); i++; continue }
                if (c == ";" || c == "|") { endcmd(); i++; continue }
                if (c == "&") {
                    p = substr(line, i - 1, 1)
                    if (p == ">" || p == "<" || d == ">") { add(c); i++; continue }
                    endcmd(); i++; continue
                }
                add(c); i++
            }
            while (lv > 0) pop()
            endcmd()
        }
        END {
            print "invocations " (invocations + 0) " probes " (probes + 0)
            exit found ? 1 : 0
        }
    ' "$@"
}


# files <root>: the files the check reads, relative to <root>, one per line.
files() {
    (
        cd "$1"
        for file in .github/workflows/*.yml .github/workflows/*.yaml scripts/*.sh; do
            [ -f "$file" ] || continue
            case ${file##*/} in
                *.test.sh | *adversary* | check-downloads.sh) continue ;;
            esac
            echo "$file"
        done
    )
}

check() {
    root=$1
    list=$(files "$root")
    if [ -z "$list" ]; then
        echo "check-downloads: $root holds no workflow and no script" >&2
        return 1
    fi
    # The file names hold no blank: one word each.
    # shellcheck disable=SC2086
    out=$(cd "$root" && scan $list) && status=0 || status=$?
    summary=$(printf '%s\n' "$out" | tail -n 1)
    if [ "$status" -ne 0 ]; then
        printf '%s\n' "$out" | sed '$d' | sed 's/^/check-downloads: /' >&2
        echo "check-downloads: each curl download carries on its own line: $flags" >&2
        return 1
    fi
    set -- $summary
    echo "check-downloads: $2 curl invocations in $(printf '%s\n' "$list" | wc -l | tr -d ' ') files carry $flags; $4 probes judge their status themselves"
}

# --- test mode ------------------------------------------------------------------------------------

# copy <case>: a root under the work directory with the files the check reads, and nothing else.
copy() {
    files "$here" | while IFS= read -r file; do
        mkdir -p "$work/$1/${file%/*}"
        cp "$here/$file" "$work/$1/$file"
    done
}

# line_of <file> <text>: the first line of <file> in this tree that holds <text>. Run as $(...),
# so a miss ends the test run (set -e) rather than counting in a subshell.
line_of() {
    n=$(grep -n -F -e "$2" "$here/$1" | head -n 1 | cut -d : -f 1)
    if [ -z "$n" ]; then
        echo "check-downloads: FAIL: no line of $1 holds $2: a case's anchor moved" >&2
        exit 1
    fi
    echo "$n"
}

# expect_refused <case> <file> <line>...: the check refuses the copy <case> naming <file>:<line>
# for each line.
expect_refused() {
    name=$1
    file=$2
    shift 2
    if check "$work/$name" >"$work/$name.out" 2>&1; then
        echo "check-downloads: FAIL: case $name: the check passed a copy with a fault in $file: $(cat "$work/$name.out")" >&2
        failures=$((failures + 1))
        return
    fi
    for n in "$@"; do
        if ! grep -q -F -e "check-downloads: $file:$n: " "$work/$name.out"; then
            echo "check-downloads: FAIL: case $name: the refusal does not name $file:$n: $(cat "$work/$name.out")" >&2
            failures=$((failures + 1))
        fi
    done
}

# edited <case> <file> <sed expression> <line>: the copy with that edit of <file> is refused naming
# <file>:<line>.
edited() {
    cases=$((cases + 1))
    copy "$1"
    sed "$3" "$here/$2" >"$work/$1/$2"
    if cmp -s "$here/$2" "$work/$1/$2"; then
        echo "check-downloads: FAIL: case $1: the edit '$3' changed nothing in $2" >&2
        failures=$((failures + 1))
        return
    fi
    expect_refused "$1" "$2" "$4"
}

# appended <case> <file> <line>...: the copy with those lines added at the end of <file> is
# refused naming each added line.
appended() {
    name=$1
    file=$2
    shift 2
    cases=$((cases + 1))
    copy "$name"
    n=$(wc -l <"$work/$name/$file" | tr -d ' ')
    lines=""
    for text in "$@"; do
        printf '%s\n' "$text" >>"$work/$name/$file"
        n=$((n + 1))
        lines="$lines $n"
    done
    # shellcheck disable=SC2086
    expect_refused "$name" "$file" $lines
}

if [ "${1:-}" = test ]; then
    here=$(cd "$(dirname "$0")/.." && pwd)
    work=$here/target/check-downloads
    rm -rf "$work"
    mkdir -p "$work"
    failures=0
    cases=0
    # The fault lines name the command from a variable, so no line of this file is an invocation.
    c=curl
    ci=.github/workflows/ci.yml
    release=.github/workflows/release.yml
    fetch=scripts/firecracker-fetch.sh
    probes=scripts/release-linux-binary.sh

    n=$(line_of "$ci" '--output "$RUNNER_TEMP/task.tar.gz"')
    edited adversary_a_workflow_curl_without_retry_all_errors "$ci" "${n}s/ --retry-all-errors//" "$n"
    n=$(line_of "$fetch" '--output "$file$part"')
    edited adversary_a_script_curl_without_retry_max_time "$fetch" "${n}s/ --retry-max-time 120//" "$n"
    n=$(line_of "$release" '--output "$RUNNER_TEMP/$zig.tar.xz"')
    edited adversary_retry_three_is_refused "$release" "${n}s/ --retry 5 / --retry 3 /" "$n"
    n=$(line_of "$ci" '--output "$RUNNER_TEMP/$archive.tar.gz"')
    edited adversary_retry_fifty_is_refused "$ci" "${n}s/ --retry 5 / --retry 50 /" "$n"
    n=$(line_of "$ci" '--output "$RUNNER_TEMP/$archive" ')
    edited adversary_retry_max_time_1200_is_refused "$ci" "${n}s/ --retry-max-time 120 / --retry-max-time 1200 /" "$n"
    n=$(line_of "$release" '--output "$RUNNER_TEMP/$zigbuild.tar.xz"')
    edited adversary_a_second_retry_value_is_refused "$release" "${n}s/ --retry-max-time 120 / --retry-max-time 120 --retry 3 /" "$n"
    appended adversary_curl_after_a_shell_word_is_read scripts/within.sh \
        "if ! $c --fail --retry 5 --retry-max-time 120 --output f file:///absent; then :; fi" \
        "while $c --fail --retry 5 --retry-max-time 120 --output f file:///absent; do :; done" \
        "if true; then $c --fail --retry 5 --retry-max-time 120 --output f file:///absent; fi"
    appended adversary_a_new_workflow_file_is_read .github/workflows/pages.yml \
        "          $c --fail --silent --show-error --location --retry 3 --output f file:///absent"
    n=$(line_of "$ci" '--output "$RUNNER_TEMP/$archive.tar.gz"')
    edited adversary_flags_on_a_continuation_line_are_refused "$ci" \
        "${n}s/ --retry 5 --retry-all-errors --retry-max-time 120\\(.*\\)\$/\\1\\n            --retry 5 --retry-all-errors --retry-max-time 120 \\\\/" "$n"
    appended adversary_curl_in_a_command_substitution_is_read scripts/postgres-lane.sh \
        "x=\$($c --fail -o f file:///absent)"
    appended adversary_a_step_run_line_is_read .github/workflows/pages.yml \
        "      - run: $c --fail --retry 3 --output f file:///absent"
    n=$(line_of "$probes" '"$livez") || true')
    edited adversary_a_probe_without_max_time_is_refused "$probes" "${n}s/ --max-time 5//" "$n"

    # --- Adversary, wave 57 U2 round 1 ---------------------------------------------------------
    # A call that lacks --fail alone: every case above lacks a retry flag as well, so the check
    # would pass them all if it no longer asked for --fail.
    n=$(line_of "$ci" '--output "$RUNNER_TEMP/task.tar.gz"')
    edited adversary_a_curl_without_fail_alone_is_refused "$ci" "${n}s/ --fail / /" "$n"
    # Every listed position, each line without --retry-all-errors: the cases above reach only
    # line start, $(, ;, if, !, then, while and run:.
    appended adversary_curl_after_every_listed_position_is_read scripts/within.sh \
        "for u in a; do $c --fail --retry 5 --retry-max-time 120 --output f file:///absent; done" \
        "if false; then :; else $c --fail --retry 5 --retry-max-time 120 --output f file:///absent; fi" \
        "if false; then :; elif $c --fail --retry 5 --retry-max-time 120 --output f file:///absent; then :; fi" \
        "until $c --fail --retry 5 --retry-max-time 120 --output f file:///absent; do :; done" \
        "time $c --fail --retry 5 --retry-max-time 120 --output f file:///absent" \
        "exec $c --fail --retry 5 --retry-max-time 120 --output f file:///absent" \
        "command $c --fail --retry 5 --retry-max-time 120 --output f file:///absent" \
        "true | $c --fail --retry 5 --retry-max-time 120 --output f file:///absent" \
        "true && $c --fail --retry 5 --retry-max-time 120 --output f file:///absent" \
        "false || $c --fail --retry 5 --retry-max-time 120 --output f file:///absent" \
        "true & $c --fail --retry 5 --retry-max-time 120 --output f file:///absent" \
        "{ $c --fail --retry 5 --retry-max-time 120 --output f file:///absent; }" \
        "( $c --fail --retry 5 --retry-max-time 120 --output f file:///absent )" \
        "x=\`$c --fail --retry 5 --retry-max-time 120 --output f file:///absent\`"
    # The probe exemption needs both --max-time and --write-out '%{http_code}'.
    appended adversary_a_download_with_max_time_alone_is_refused scripts/within.sh \
        "$c --max-time 300 --output f file:///absent" \
        "$c --max-time 5 --write-out '%{size_download}' --output f file:///absent"
    # Two downloads on one line, the flag set on the first only: the second does not retry.
    appended adversary_a_second_curl_on_one_line_is_read scripts/within.sh \
        "$c --fail --retry 5 --retry-all-errors --retry-max-time 120 --output a file:///absent-a && $c --fail --output b file:///absent-b" \
        "if ! $c --fail --retry 5 --retry-all-errors --retry-max-time 120 --output a file:///absent; then $c --fail --output a file:///mirror; fi"
    # A download behind an assignment, a command that runs its arguments, or a path.
    appended adversary_curl_after_a_prefix_is_read scripts/within.sh \
        "GH_TOKEN=x $c --fail --output f file:///absent" \
        "sudo $c --fail --output f file:///absent" \
        "env $c --fail --output f file:///absent" \
        "timeout 60 $c --fail --output f file:///absent" \
        "echo file:///absent | xargs $c --fail --output f" \
        "/usr/bin/$c --fail --output f file:///absent"
    # A comment and an echo that name the command are not invocations: the check passes them.
    cases=$((cases + 1))
    name=adversary_a_line_that_only_names_curl_passes
    copy "$name"
    printf '%s\n' "# Fetch the pins ($c retries on any error)." \
        "echo \"the download failed; $c said no\" >&2" >>"$work/$name/scripts/within.sh"
    if ! check "$work/$name" >"$work/$name.out" 2>&1; then
        echo "check-downloads: FAIL: case $name: a comment and an echo that name the command are refused: $(cat "$work/$name.out")" >&2
        failures=$((failures + 1))
    fi

    # The five probes of release-linux-binary.sh, as they are, pass as probes.
    cases=$((cases + 1))
    mkdir -p "$work/the_probes_pass/scripts"
    cp "$here/$probes" "$work/the_probes_pass/$probes"
    if ! check "$work/the_probes_pass" >"$work/the_probes_pass.out" 2>&1; then
        echo "check-downloads: FAIL: case the_probes_pass: the probes are refused: $(cat "$work/the_probes_pass.out")" >&2
        failures=$((failures + 1))
    elif ! grep -q '; 5 probes judge' "$work/the_probes_pass.out"; then
        echo "check-downloads: FAIL: case the_probes_pass: the check did not read five probes: $(cat "$work/the_probes_pass.out")" >&2
        failures=$((failures + 1))
    fi

    # The unchanged copy passes.
    cases=$((cases + 1))
    copy the_tree_passes
    if ! check "$work/the_tree_passes" >"$work/the_tree_passes.out" 2>&1; then
        echo "check-downloads: FAIL: case the_tree_passes: the unchanged copy is refused: $(cat "$work/the_tree_passes.out")" >&2
        failures=$((failures + 1))
    fi

    # No line of this script is an invocation: it skips itself by name, and it would pass anyway.
    cases=$((cases + 1))
    self=$(scan "$here/scripts/check-downloads.sh" 2>&1) || true
    if [ "$self" != "invocations 0 probes 0" ]; then
        echo "check-downloads: FAIL: case this_script_holds_no_invocation: $self" >&2
        failures=$((failures + 1))
    fi

    if [ "$failures" -ne 0 ]; then
        echo "check-downloads: $failures of $cases case(s) failed" >&2
        exit 1
    fi
    rm -rf "$work"
    echo "check-downloads: $cases cases passed"
    exit 0
fi

if [ "${1:-}" = check ]; then
    check "${2:-$(cd "$(dirname "$0")/.." && pwd)}"
    exit
fi
echo "usage: check-downloads.sh check [<root>] | test" >&2
exit 2
