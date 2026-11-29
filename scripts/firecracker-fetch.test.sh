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
# - a pin file without the kernel, or with a line of another shape, fails.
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
    $2 !~ /^https:\/\/[^ ]+$/ || $3 !~ /^[0-9a-f]{64}$/ { print FNR ": " $0; next }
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

rm -rf "$work"
if [ "$failures" -ne 0 ]; then
    echo "firecracker-fetch-test: $failures of $cases case(s) failed" >&2
    exit 1
fi
echo "firecracker-fetch-test: $cases cases passed"
