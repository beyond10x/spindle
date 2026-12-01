#!/bin/sh
# Cases for scripts/firecracker-fetch.sh (story:firecracker-vm-cases-measured), on file:// sources
# under target/, so no case reaches the network. POSIX sh; run as `sh scripts/firecracker-fetch.test.sh`.
#
# - the tree's pin file names one https URL and one sha256 for the Firecracker release and for
#   the guest kernel, and nothing else;
# - a fetch writes target/firecracker/firecracker (executable, the release's binary) and
#   target/firecracker/vmlinux (the kernel);
# - a second fetch with both files present downloads nothing (its sources are gone and it passes);
# - a pin whose digest the file does not have fails, names the file, and leaves nothing under
#   that name;
# - a fetch whose source changed under an unchanged pin fails and keeps the binary it had;
# - a pin file without the kernel, or with a line of another shape, fails;
# - a source missing at the first attempt is fetched on a retry, through the real curl with the
#   script's own flags (story:ci-downloads-retry-every-error).
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
fetch=${FIRECRACKER_FETCH:-$root/scripts/firecracker-fetch.sh}
pins=${FIRECRACKER_PINS:-$root/scripts/firecracker-pins}
work=$root/target/firecracker-fetch-test
rm -rf "$work"
mkdir -p "$work"

failures=0
cases=0

fail() {
    echo "firecracker-fetch-test: FAIL: $*" >&2
    failures=$((failures + 1))
}

digest() {
    sha256sum "$1" | cut -d ' ' -f 1
}

# --- The tree's pin file ------------------------------------------------------------------------

cases=$((cases + 1))
shape=$(awk '
    NF != 3 { print FNR ": " $0; next }
    $1 != "firecracker" && $1 != "vmlinux" { print FNR ": " $0; next }
    $2 !~ /^https:\/\/[^ ]+$/ || $3 !~ /^[0-9a-f][0-9a-f]*$/ || length($3) != 64 { print FNR ": " $0; next }
    { seen[$1]++ }
    END { if (seen["firecracker"] != 1 || seen["vmlinux"] != 1) print "not one firecracker and one vmlinux line" }
' "$pins")
[ -z "$shape" ] || fail "$pins is not one 'firecracker <https URL> <sha256>' and one 'vmlinux <https URL> <sha256>' line: $shape"

cases=$((cases + 1))
url=$(awk '$1 == "firecracker" { print $2 }' "$pins")
case ${url##*/} in
    firecracker-v*-x86_64.tgz) ;;
    *) fail "$pins: the firecracker URL does not name a release tgz firecracker-v<version>-x86_64.tgz: $url" ;;
esac

# --- A release and a kernel served from file:// ------------------------------------------------

src=$work/src
mkdir -p "$src/release-v9.9.9-x86_64"
printf '#!/bin/sh\necho firecracker v9.9.9\n' >"$src/release-v9.9.9-x86_64/firecracker-v9.9.9-x86_64"
printf 'not the binary\n' >"$src/release-v9.9.9-x86_64/jailer-v9.9.9-x86_64"
tar -czf "$src/firecracker-v9.9.9-x86_64.tgz" -C "$src" release-v9.9.9-x86_64
printf 'a guest kernel\n' >"$src/vmlinux-6.1.1"
tgz_sum=$(digest "$src/firecracker-v9.9.9-x86_64.tgz")
kernel_sum=$(digest "$src/vmlinux-6.1.1")

# pins <file> <tgz digest> <kernel digest>
write_pins() {
    {
        echo "firecracker file://$src/firecracker-v9.9.9-x86_64.tgz $2"
        echo "vmlinux file://$src/vmlinux-6.1.1 $3"
    } >"$1"
}

good=$work/pins
write_pins "$good" "$tgz_sum" "$kernel_sum"
out=$work/out

# The first fetch writes both files.
cases=$((cases + 1))
if sh "$fetch" "$good" "$out/fc" >"$work/first.log" 2>&1; then
    [ -x "$out/fc/firecracker" ] && [ "$("$out/fc/firecracker")" = "firecracker v9.9.9" ] ||
        fail "the fetch did not write the release's binary as an executable firecracker"
    [ "$(cat "$out/fc/vmlinux" 2>/dev/null)" = "a guest kernel" ] ||
        fail "the fetch did not write the kernel as vmlinux"
else
    fail "the fetch of good pins failed: $(cat "$work/first.log")"
fi

# A second fetch downloads nothing: the sources are gone, and it passes. It writes nothing either:
# the binary and the link keep their inodes, so a VM test executing the binary is not touched.
cases=$((cases + 1))
mv "$src" "$work/src.away"
before=$(ls -i -d "$out/fc/firecracker" "$out/fc/vmlinux" | awk '{ print $1 }' | tr '\n' ' ')
if sh "$fetch" "$good" "$out/fc" >"$work/second.log" 2>&1; then
    [ "$("$out/fc/firecracker")" = "firecracker v9.9.9" ] && [ "$(cat "$out/fc/vmlinux")" = "a guest kernel" ] ||
        fail "the second fetch changed what the first wrote"
    after=$(ls -i -d "$out/fc/firecracker" "$out/fc/vmlinux" | awk '{ print $1 }' | tr '\n' ' ')
    [ "$before" = "$after" ] ||
        fail "the second fetch with everything in place rewrote the binary or the link (inodes $before, then $after)"
else
    fail "the second fetch with both files present tried to download: $(cat "$work/second.log")"
fi
mv "$work/src.away" "$src"

# Two fetches at once into an empty directory both pass and leave one whole binary and no part file.
cases=$((cases + 1))
sh "$fetch" "$good" "$out/twice" >"$work/twice-a.log" 2>&1 &
a=$!
sh "$fetch" "$good" "$out/twice" >"$work/twice-b.log" 2>&1 &
b=$!
sa=0
wait "$a" || sa=$?
sb=0
wait "$b" || sb=$?
[ "$sa" -eq 0 ] && [ "$sb" -eq 0 ] || fail "one of two fetches at once failed: $(cat "$work/twice-a.log" "$work/twice-b.log")"
[ "$("$out/twice/firecracker")" = "firecracker v9.9.9" ] && [ "$(cat "$out/twice/vmlinux")" = "a guest kernel" ] ||
    fail "two fetches at once left no whole binary and kernel"
[ -z "$(ls -a "$out/twice" | grep part)" ] || fail "two fetches at once left part files: $(ls -a "$out/twice")"

# A changed kernel digest fails, names the file and leaves no kernel under its name.
cases=$((cases + 1))
bad=$work/pins.bad-kernel
write_pins "$bad" "$tgz_sum" "$(printf '%064d' 0)"
if sh "$fetch" "$bad" "$out/bad-kernel" >"$work/bad-kernel.log" 2>&1; then
    fail "the fetch passed a kernel whose digest is not the pinned one"
else
    grep -q 'vmlinux-6.1.1' "$work/bad-kernel.log" ||
        fail "the failed fetch does not name the file whose digest differs: $(cat "$work/bad-kernel.log")"
    [ ! -e "$out/bad-kernel/vmlinux" ] && [ ! -e "$out/bad-kernel/vmlinux-6.1.1" ] ||
        fail "the failed fetch left a kernel under its name"
    [ -z "$(ls -a "$out/bad-kernel" | grep part)" ] || fail "the failed fetch left a part file: $(ls -a "$out/bad-kernel")"
fi

# A changed release digest fails and names the file; the same holds over a present good copy.
cases=$((cases + 1))
bad=$work/pins.bad-release
write_pins "$bad" "$(printf '%064d' 0)" "$kernel_sum"
if sh "$fetch" "$bad" "$out/fc" >"$work/bad-release.log" 2>&1; then
    fail "the fetch passed a release whose digest is not the pinned one"
else
    grep -q 'firecracker-v9.9.9-x86_64.tgz' "$work/bad-release.log" ||
        fail "the failed fetch does not name the release file: $(cat "$work/bad-release.log")"
fi

# A source changed under an unchanged pin fails and the binary written before stays.
cases=$((cases + 1))
fresh=$work/out/fresh
sh "$fetch" "$good" "$fresh" >/dev/null 2>&1 || fail "the fetch of good pins into $fresh failed"
rm -f "$fresh/firecracker-v9.9.9-x86_64.tgz"
printf '#!/bin/sh\necho swapped\n' >"$src/release-v9.9.9-x86_64/firecracker-v9.9.9-x86_64"
tar -czf "$src/firecracker-v9.9.9-x86_64.tgz" -C "$src" release-v9.9.9-x86_64
if sh "$fetch" "$good" "$fresh" >"$work/swapped.log" 2>&1; then
    fail "the fetch passed a release whose bytes changed under its pin"
fi
[ "$("$fresh/firecracker")" = "firecracker v9.9.9" ] ||
    fail "a failed fetch replaced the binary written before"

# A pin file without the kernel line fails.
cases=$((cases + 1))
grep '^firecracker ' "$good" >"$work/pins.no-kernel"
if sh "$fetch" "$work/pins.no-kernel" "$out/no-kernel" >"$work/no-kernel.log" 2>&1; then
    fail "the fetch passed a pin file without a vmlinux line"
fi

# A pin line of another shape fails.
cases=$((cases + 1))
{
    cat "$good"
    echo "firecracker file://$src/other.tgz"
} >"$work/pins.short"
if sh "$fetch" "$work/pins.short" "$out/short" >"$work/short.log" 2>&1; then
    fail "the fetch passed a pin line without a digest"
fi

# --- Adversary, wave 42 U2 (story:firecracker-vm-cases-measured) --------------------------------
# Each case builds its own release and kernel under $work/adv: the cases above change $src.

adv=$work/adv
mkdir -p "$adv"

# release <dir> <version> <text>: <dir>/firecracker-v<version>-x86_64.tgz, whose binary prints <text>.
release() {
    mkdir -p "$1/release-v$2-x86_64"
    printf '#!/bin/sh\necho %s\n' "$3" >"$1/release-v$2-x86_64/firecracker-v$2-x86_64"
    tar -czf "$1/firecracker-v$2-x86_64.tgz" -C "$1" "release-v$2-x86_64"
}

# adv_pins <file> <release tgz> <kernel>: a pin file naming both, each with its own digest.
adv_pins() {
    {
        echo "firecracker file://$2 $(digest "$2")"
        echo "vmlinux file://$3 $(digest "$3")"
    } >"$1"
}

# A kernel whose URL ends in vmlinux: a fetch that passes leaves vmlinux reading as that kernel,
# not a link to itself. (On 4bc2e0c29 GNU mv refuses the link step, "are the same file", and the
# fetch fails with the kernel in place; a link step that replaced the file would pass here.)
cases=$((cases + 1))
d=$adv/named-vmlinux
mkdir -p "$d/kernel"
release "$d" 9.9.9 "firecracker named-vmlinux"
printf 'a kernel named vmlinux\n' >"$d/kernel/vmlinux"
adv_pins "$d/pins" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/kernel/vmlinux"
if sh "$fetch" "$d/pins" "$d/out" >"$d.log" 2>&1; then
    [ "$(cat "$d/out/vmlinux" 2>&1)" = "a kernel named vmlinux" ] ||
        fail "adversary: a kernel URL ending in /vmlinux: the fetch exited 0 and $d/out/vmlinux is not the kernel ($(ls -l "$d/out/vmlinux" 2>&1); cat: $(cat "$d/out/vmlinux" 2>&1)): $(cat "$d.log")"
fi

# A kernel pin moved to another kernel over a directory that holds the old one: vmlinux is the new one.
cases=$((cases + 1))
d=$adv/bump-kernel
release "$d" 9.9.9 "firecracker bump-kernel"
printf 'kernel one\n' >"$d/vmlinux-6.1.1"
printf 'kernel two\n' >"$d/vmlinux-6.1.2"
adv_pins "$d/pins.1" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
adv_pins "$d/pins.2" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.2"
if sh "$fetch" "$d/pins.1" "$d/out" >"$d.1.log" 2>&1 && sh "$fetch" "$d/pins.2" "$d/out" >"$d.2.log" 2>&1; then
    [ "$(cat "$d/out/vmlinux")" = "kernel two" ] ||
        fail "adversary: after a kernel pin moved to vmlinux-6.1.2, vmlinux is still $(cat "$d/out/vmlinux")"
else
    fail "adversary: a fetch of a moved kernel pin failed: $(cat "$d.1.log" "$d.2.log")"
fi

# A release pin moved to a newer release over a directory that holds the old binary: firecracker
# is the new release's binary.
cases=$((cases + 1))
d=$adv/bump-release
release "$d" 9.9.9 "firecracker old"
release "$d" 9.9.10 "firecracker new"
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins.1" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
adv_pins "$d/pins.2" "$d/firecracker-v9.9.10-x86_64.tgz" "$d/vmlinux-6.1.1"
if sh "$fetch" "$d/pins.1" "$d/out" >"$d.1.log" 2>&1 && sh "$fetch" "$d/pins.2" "$d/out" >"$d.2.log" 2>&1; then
    [ "$("$d/out/firecracker")" = "firecracker new" ] ||
        fail "adversary: after the release pin moved to v9.9.10, firecracker is still: $("$d/out/firecracker")"
else
    fail "adversary: a fetch of a moved release pin failed: $(cat "$d.1.log" "$d.2.log")"
fi

# A release whose digest is the pinned one and that holds no firecracker binary fails and writes none.
cases=$((cases + 1))
d=$adv/no-member
mkdir -p "$d/release-v9.9.9-x86_64"
printf 'only the jailer\n' >"$d/release-v9.9.9-x86_64/jailer-v9.9.9-x86_64"
tar -czf "$d/firecracker-v9.9.9-x86_64.tgz" -C "$d" release-v9.9.9-x86_64
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
if sh "$fetch" "$d/pins" "$d/out" >"$d.log" 2>&1; then
    fail "adversary: the fetch passed a release that holds no firecracker binary: $(cat "$d.log")"
fi
[ ! -e "$d/out/firecracker" ] || fail "adversary: a release without its binary left $d/out/firecracker"

# A release whose firecracker binary is empty fails and writes none.
cases=$((cases + 1))
d=$adv/empty-member
mkdir -p "$d/release-v9.9.9-x86_64"
: >"$d/release-v9.9.9-x86_64/firecracker-v9.9.9-x86_64"
tar -czf "$d/firecracker-v9.9.9-x86_64.tgz" -C "$d" release-v9.9.9-x86_64
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
if sh "$fetch" "$d/pins" "$d/out" >"$d.log" 2>&1; then
    fail "adversary: the fetch passed a release whose firecracker binary is empty: $(cat "$d.log")"
fi
[ ! -e "$d/out/firecracker" ] || fail "adversary: a release with an empty binary left $d/out/firecracker"

# A pin file without the kernel line is refused before anything is downloaded.
cases=$((cases + 1))
d=$adv/no-kernel
release "$d" 9.9.9 "firecracker no-kernel"
echo "firecracker file://$d/firecracker-v9.9.9-x86_64.tgz $(digest "$d/firecracker-v9.9.9-x86_64.tgz")" >"$d/pins"
if sh "$fetch" "$d/pins" "$d/out" >"$d.log" 2>&1; then
    fail "adversary: the fetch passed a pin file without a vmlinux line"
fi
[ ! -e "$d/out/firecracker-v9.9.9-x86_64.tgz" ] && [ ! -e "$d/out/firecracker" ] ||
    fail "adversary: a pin file without a vmlinux line still downloaded the release: $(ls "$d/out")"

# A pin line with a fourth field is refused.
cases=$((cases + 1))
d=$adv/four-fields
release "$d" 9.9.9 "firecracker four-fields"
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins.good" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
sed '2s/$/ extra/' "$d/pins.good" >"$d/pins"
if sh "$fetch" "$d/pins" "$d/out" >"$d.log" 2>&1; then
    fail "adversary: the fetch passed a pin line with a fourth field: $(sed -n 2p "$d/pins")"
fi

# A third line under another name is refused: the pin file is one firecracker and one vmlinux line.
cases=$((cases + 1))
d=$adv/third-name
release "$d" 9.9.9 "firecracker third-name"
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
echo "jailer file://$d/vmlinux-6.1.1 $(digest "$d/vmlinux-6.1.1")" >>"$d/pins"
if sh "$fetch" "$d/pins" "$d/out" >"$d.log" 2>&1; then
    fail "adversary: the fetch passed a pin file with a third line named jailer"
fi

# A binary that lost its execute bit, with the release's bytes, is executable after the next fetch.
cases=$((cases + 1))
d=$adv/mode
release "$d" 9.9.9 "firecracker mode"
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
if sh "$fetch" "$d/pins" "$d/out" >"$d.1.log" 2>&1; then
    chmod 644 "$d/out/firecracker"
    sh "$fetch" "$d/pins" "$d/out" >"$d.2.log" 2>&1 || fail "adversary: the second fetch failed: $(cat "$d.2.log")"
    [ -x "$d/out/firecracker" ] ||
        fail "adversary: a fetch over a firecracker without its execute bit left it not executable"
else
    fail "adversary: the fetch failed: $(cat "$d.1.log")"
fi

# --- --check, which check:vm runs after its test step (round 2) -----------------------------------
# It passes on what a fetch left, downloads and writes nothing, and fails naming each file that
# is missing or differs.

d=$work/check
release "$d" 9.9.9 "firecracker check"
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
sh "$fetch" "$d/pins" "$d/out" >"$d.fetch.log" 2>&1 || fail "check: the fetch failed: $(cat "$d.fetch.log")"
mkdir -p "$d/away"
mv "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1" "$d/away/"

# What a fetch left passes, with the sources gone, and nothing in the directory changes.
cases=$((cases + 1))
before=$(ls -l -i -A "$d/out")
sh "$fetch" --check "$d/pins" "$d/out" >"$d.ok.log" 2>&1 ||
    fail "check: --check refused what a fetch left: $(cat "$d.ok.log")"
[ "$(ls -l -i -A "$d/out")" = "$before" ] || fail "check: --check changed the directory"

# A directory the fetch never filled fails, names the files and downloads nothing.
cases=$((cases + 1))
if sh "$fetch" --check "$d/pins" "$d/empty" >"$d.empty.log" 2>&1; then
    fail "check: --check passed a directory without the release and the kernel"
fi
grep -q 'firecracker-v9.9.9-x86_64.tgz' "$d.empty.log" && grep -q 'vmlinux-6.1.1' "$d.empty.log" ||
    fail "check: --check does not name both missing files: $(cat "$d.empty.log")"
[ ! -e "$d/empty" ] || fail "check: --check wrote $d/empty"

# A binary that is not the release's fails.
cases=$((cases + 1))
cp -p "$d/out/firecracker" "$d/firecracker.kept"
printf '#!/bin/sh\necho swapped\n' >"$d/out/firecracker"
if sh "$fetch" --check "$d/pins" "$d/out" >"$d.swapped.log" 2>&1; then
    fail "check: --check passed a firecracker that is not the release's"
fi
mv -f "$d/firecracker.kept" "$d/out/firecracker"

# A kernel link that points elsewhere fails.
cases=$((cases + 1))
ln -sfn firecracker "$d/out/vmlinux"
if sh "$fetch" --check "$d/pins" "$d/out" >"$d.link.log" 2>&1; then
    fail "check: --check passed a vmlinux that does not link to the pinned kernel"
fi

# --- Retries (story:ci-downloads-retry-every-error) ----------------------------------------------
# a_source_missing_at_the_first_attempt_is_fetched_on_a_retry: the real curl, with the script's
# arguments unchanged, on a release source that appears only once the first attempt has failed.
# A missing file:// source is curl's exit 37, which --retry alone does not retry, as it does not
# retry an HTTP 618; --retry-all-errors does.
# The wrapper reads no wording of curl's: under the script's --silent --show-error, curl writes to
# stderr only the one line of each failed attempt, so the first byte on its stderr is the first
# attempt's failure, and the count of its lines is the count of failed attempts. stderr is
# unbuffered, and each line is written before curl waits to retry.

cases=$((cases + 1))
d=$work/retry
release "$d" 9.9.9 "firecracker retried"
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
mv "$d/firecracker-v9.9.9-x86_64.tgz" "$d/firecracker-v9.9.9-x86_64.tgz.later"
mkdir -p "$d/bin"
{
    echo '#!/bin/sh'
    echo '[ -x "$REAL_CURL" ] && [ "$REAL_CURL" != "$0" ] || { echo "curl wrapper: REAL_CURL is not the real curl: $REAL_CURL" >&2; exit 2; }'
    echo 'for a in "$@"; do url=$a; done'
    echo 'path=${url#file://}'
    echo 'errors=$RETRY_TRACE_DIR/${path##*/}.stderr'
    echo ': >"$errors"'
    echo '"$REAL_CURL" "$@" 2>"$errors" &'
    echo 'pid=$!'
    echo 'if [ -e "$path.later" ]; then'
    echo '    while kill -0 "$pid" 2>/dev/null; do'
    echo '        if [ -s "$errors" ]; then'
    echo '            mv "$path.later" "$path"'
    echo '            break'
    echo '        fi'
    echo '        sleep 0.05'
    echo '    done'
    echo 'fi'
    echo 'status=0'
    echo 'wait "$pid" || status=$?'
    echo 'cat "$errors" >&2'
    echo 'exit "$status"'
} >"$d/bin/curl"
chmod 755 "$d/bin/curl"
errors=$d/firecracker-v9.9.9-x86_64.tgz.stderr
real_curl=$(command -v curl)
if PATH="$d/bin:$PATH" REAL_CURL=$real_curl RETRY_TRACE_DIR=$d sh "$fetch" "$d/pins" "$d/out" >"$d.log" 2>&1; then
    [ "$("$d/out/firecracker" 2>&1)" = "firecracker retried" ] ||
        fail "retry: the fetch exited 0 and $d/out/firecracker is not the release's binary: $(cat "$d.log")"
    # At least two attempts: one or more that failed, each one line on stderr, then the one that
    # read the source (curl exited 0).
    failed=$(wc -l <"$errors" 2>/dev/null | tr -d ' ')
    [ "${failed:-0}" -ge 1 ] ||
        fail "retry: the fetch passed without a failed attempt before it, so the source was there at the first: $(cat "$d.log")"
else
    fail "retry: a release source missing at the first attempt was not fetched on a retry: $(cat "$d.log")"
fi

# --- Adversary, wave 57 U2 round 1 ---------------------------------------------------------------
# adversary_the_retry_case_holds_on_the_runners_curl: the retry case's own wrapper, on a curl that
# writes --trace-ascii as curl 8.10.1 and older do. The gate job runs this test on ubuntu-24.04,
# whose curl is 8.5. There an info line starts "== Info: ", not "* " (src/tool_cb_dbg.c), and a
# missing file:// source reads "Couldn't open file", not "Could not open file" (lib/file.c). The
# real curl runs under a shim that rewords its stderr that way, line by line.

cases=$((cases + 1))
d=$work/retry-runner-curl
release "$d" 9.9.9 "firecracker retried"
printf 'a guest kernel\n' >"$d/vmlinux-6.1.1"
adv_pins "$d/pins" "$d/firecracker-v9.9.9-x86_64.tgz" "$d/vmlinux-6.1.1"
mv "$d/firecracker-v9.9.9-x86_64.tgz" "$d/firecracker-v9.9.9-x86_64.tgz.later"
mkdir -p "$d/bin" "$d/older"
if [ -x "$work/retry/bin/curl" ]; then
    cp "$work/retry/bin/curl" "$d/bin/curl"
    {
        echo '#!/bin/sh'
        echo "real=$(command -v curl)"
        echo 'st=$0.status.$$'
        printf '%s\n' '{ { "$real" "$@" 2>&1 1>&3 3>&-; echo $? >"$st"; } | awk '\''{ gsub(/Could not open file/, "Couldn\047t open file"); sub(/^\* /, "== Info: "); print; fflush() }'\'' >&2; } 3>&1'
        echo 's=$(cat "$st"); rm -f "$st"; exit "$s"'
    } >"$d/older/curl"
    chmod 755 "$d/older/curl"
    started=$(date +%s)
    if PATH="$d/bin:$PATH" REAL_CURL=$d/older/curl RETRY_TRACE_DIR=$d sh "$fetch" "$d/pins" "$d/out" >"$d.log" 2>&1; then
        [ "$("$d/out/firecracker" 2>&1)" = "firecracker retried" ] ||
            fail "adversary_the_retry_case_holds_on_the_runners_curl: the fetch exited 0 and $d/out/firecracker is not the release's binary: $(cat "$d.log")"
    else
        fail "adversary_the_retry_case_holds_on_the_runners_curl: on curl 8.5's trace wording the source never appeared and the fetch failed after $(($(date +%s) - started)) s: $(cat "$d.log"); trace: $(head -n 4 "$d/firecracker-v9.9.9-x86_64.tgz.trace" 2>&1)"
    fi
else
    fail "adversary_the_retry_case_holds_on_the_runners_curl: the retry case left no wrapper at $work/retry/bin/curl"
fi

rm -rf "$work"
if [ "$failures" -ne 0 ]; then
    echo "firecracker-fetch-test: $failures of $cases case(s) failed" >&2
    exit 1
fi
echo "firecracker-fetch-test: $cases cases passed"
