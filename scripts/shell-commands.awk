# The shell reader of scripts/check-downloads.sh and scripts/check-echo.sh
# (story:ci-downloads-retry-every-error). Each prepends it to a rule that defines judge(), which is
# called once for each command with its words in word[lv, 1..nw[lv]], and its own END.
#
# Each line is read as POSIX sh, on its own:
#   - quotes are removed as the shell removes them: inside '...' every character stays; inside
#     "..." a backslash before $ ` " or \ is dropped and any other backslash stays; outside quotes
#     a backslash quotes the next character and is dropped, and one at the line's end continues
#     the line, which is not read on;
#   - an unquoted # that starts a word starts a comment;
#   - the line is cut into commands at an unquoted ;, |, ||, &, && (not the & of >&2 or &>), at
#     $( ... ), ` ... `, and at a ( ... ) that starts a command.
# command_word() skips the words before the command: the shell words in keyword[], a workflow
# step's run: (or - run:), assignments NAME=value, and sudo, env, nice, nohup, stdbuf, xargs and
# timeout with their options (and timeout's duration).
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
function endcmd() { endword(); if (nw[lv] > 0) judge(); nw[lv] = 0 }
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
# command_word(): the index of the command's own word, or 0 when the command has none.
function command_word(   j, n, w) {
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
    return j > n ? 0 : j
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
            if (c == "\\") {
                if (i == L) { i++; continue }
                if (d == "$" || d == "`" || d == "\"" || d == "\\") add(d)
                else add(c d)
                i += 2; continue
            }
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
