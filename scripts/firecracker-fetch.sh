#!/bin/sh
# firecracker-fetch.sh <pins> <dir>   (story:firecracker-vm-cases-measured)
#
# Fetches the Firecracker release and the guest kernel the pin file names into <dir> and checks
# each against its pinned sha256 with `sha256sum --check`. The pin file has two lines,
#
#   firecracker <URL of firecracker-v<version>-x86_64.tgz> <sha256 of that tgz>
#   vmlinux <URL of an uncompressed guest kernel> <sha256 of that kernel>
#
# and is the one place both pins live. After the checks, <dir>/firecracker is the release's
# firecracker binary and <dir>/vmlinux links to the kernel: the files check:vm hands the VM tests
# as SPINDLE_FIRECRACKER and SPINDLE_FIRECRACKER_KERNEL.
#
# A file already in <dir> with its pinned digest is not downloaded again, and a run that finds
# everything in place writes nothing, so it never touches a binary a running VM test executes.
# Every write goes to a name of this process's own and is renamed into place only after its
# check: a file whose digest is not the pinned one never takes the name, and the run fails naming
# it; two runs at once each rename whole files.
#
# firecracker-fetch.sh --check <pins> <dir> downloads and writes nothing: it exits 0 when <dir>
# holds what a passing fetch leaves there, and fails naming each file that is missing or differs.
# check:vm runs it after its test step, so a failed fetch fails check:vm without costing the
# QEMU cases their run.
set -eu

check=no
if [ "${1:-}" = --check ]; then
    check=yes
    shift
fi
if [ "$#" -ne 2 ]; then
    echo "usage: firecracker-fetch.sh [--check] <pins> <dir>" >&2
    exit 2
fi
pins=$1
dir=$2

if [ ! -f "$pins" ]; then
    echo "firecracker-fetch: no pin file $pins" >&2
    exit 1
fi
shape=$(awk '
    NF != 3 { print FNR ": " $0; next }
    $1 != "firecracker" && $1 != "vmlinux" { print FNR ": " $0; next }
    $3 !~ /^[0-9a-f][0-9a-f]*$/ || length($3) != 64 { print FNR ": " $0; next }
    { seen[$1]++ }
    END { if (seen["firecracker"] != 1 || seen["vmlinux"] != 1) print "not one firecracker and one vmlinux line" }
' "$pins")
if [ -n "$shape" ]; then
    echo "firecracker-fetch: $pins is not one 'firecracker <URL> <sha256>' and one 'vmlinux <URL> <sha256>' line: $shape" >&2
    exit 1
fi

pin() {
    awk -v name="$1" -v field="$2" '$1 == name { print $field }' "$pins"
}

if [ "$check" = yes ]; then
    status=0
    release_url=$(pin firecracker 2)
    tgz=$dir/${release_url##*/}
    binary=${release_url##*/}
    binary=${binary%.tgz}
    member=release-${binary#firecracker-}/$binary
    if [ ! -f "$tgz" ] || ! echo "$(pin firecracker 3)  $tgz" | sha256sum --check --strict --status; then
        echo "firecracker-fetch: $tgz is missing or its sha256 is not the one $pins pins" >&2
        status=1
    elif [ ! -x "$dir/firecracker" ] || ! tar -xzf "$tgz" -O "$member" 2>/dev/null | cmp -s - "$dir/firecracker"; then
        echo "firecracker-fetch: $dir/firecracker is missing, not executable or not $member of $tgz" >&2
        status=1
    fi
    kernel_url=$(pin vmlinux 2)
    kernel=${kernel_url##*/}
    if [ ! -f "$dir/$kernel" ] || ! echo "$(pin vmlinux 3)  $dir/$kernel" | sha256sum --check --strict --status; then
        echo "firecracker-fetch: $dir/$kernel is missing or its sha256 is not the one $pins pins" >&2
        status=1
    elif [ ! -L "$dir/vmlinux" ] || [ "$(readlink "$dir/vmlinux")" != "$kernel" ]; then
        echo "firecracker-fetch: $dir/vmlinux does not link to $kernel" >&2
        status=1
    fi
    if [ "$status" -eq 0 ]; then
        echo "firecracker-fetch: $dir holds the pinned $member and $kernel"
    fi
    exit "$status"
fi

mkdir -p "$dir"
part=.part.$$
trap 'rm -f "$dir"/*"$part"' EXIT

# fetch <URL> <sha256>: <dir>/<the URL's last part> holds the pinned bytes, or this fails naming it.
fetch() {
    file=$dir/${1##*/}
    if [ -f "$file" ] && echo "$2  $file" | sha256sum --check --strict --status; then
        echo "firecracker-fetch: $file is present with its pinned sha256 $2"
        return 0
    fi
    if ! curl --fail --silent --show-error --location --retry 5 --retry-all-errors --retry-max-time 120 --output "$file$part" "$1"; then
        echo "firecracker-fetch: $file: the download of $1 failed" >&2
        return 1
    fi
    if ! echo "$2  $file$part" | sha256sum --check --strict --quiet; then
        got=$(sha256sum "$file$part" | cut -d ' ' -f 1)
        echo "firecracker-fetch: $file: $1 has sha256 $got, $pins pins $2" >&2
        return 1
    fi
    mv -f "$file$part" "$file"
    echo "firecracker-fetch: $file downloaded from $1, sha256 $2"
}

status=0

release_url=$(pin firecracker 2)
if fetch "$release_url" "$(pin firecracker 3)"; then
    tgz=$dir/${release_url##*/}
    # firecracker-v1.18.0-x86_64.tgz holds release-v1.18.0-x86_64/firecracker-v1.18.0-x86_64.
    binary=${release_url##*/}
    binary=${binary%.tgz}
    member=release-${binary#firecracker-}/$binary
    if ! tar -xzf "$tgz" -O "$member" >"$dir/firecracker$part" || [ ! -s "$dir/firecracker$part" ]; then
        echo "firecracker-fetch: $tgz holds no $member" >&2
        status=1
    elif [ -x "$dir/firecracker" ] && cmp -s "$dir/firecracker$part" "$dir/firecracker"; then
        echo "firecracker-fetch: $dir/firecracker is $member of $tgz"
    else
        chmod 755 "$dir/firecracker$part"
        mv -f "$dir/firecracker$part" "$dir/firecracker"
        echo "firecracker-fetch: $dir/firecracker is now $member of $tgz"
    fi
else
    status=1
fi

kernel_url=$(pin vmlinux 2)
if fetch "$kernel_url" "$(pin vmlinux 3)"; then
    kernel=${kernel_url##*/}
    if [ -L "$dir/vmlinux" ] && [ "$(readlink "$dir/vmlinux")" = "$kernel" ]; then
        echo "firecracker-fetch: $dir/vmlinux links to $kernel"
    else
        ln -s "$kernel" "$dir/vmlinux$part"
        mv -f "$dir/vmlinux$part" "$dir/vmlinux"
        echo "firecracker-fetch: $dir/vmlinux now links to $kernel"
    fi
else
    status=1
fi

exit "$status"
