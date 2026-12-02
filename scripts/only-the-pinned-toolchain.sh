#!/bin/sh
# Uninstalls every rustup toolchain but the one rust-toolchain.toml pins. Swatinem/rust-cache hashes
# the version of every installed toolchain (rustup toolchain list) into the environment part of its
# cache key, so a runner image's own stable, which this project never builds with, moved the key
# when the image went from 1.100.0 to 1.100.1 and the Gate restored no cache. With the pin alone
# installed the key changes when the pin, Cargo.lock or a manifest does, and not with the image.
# Each workflow runs it as the step right before its rust-cache step, after the toolchain step.
#
# RUST_TOOLCHAIN_FILE names another toolchain file (the tests). POSIX sh.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
file=${RUST_TOOLCHAIN_FILE:-$root/rust-toolchain.toml}
pin=$(sed -n 's/^channel *= *"\([^"]*\)" *$/\1/p' "$file")
if [ -z "$pin" ] || [ "$(printf '%s\n' "$pin" | grep -c .)" -ne 1 ]; then
    echo "only-the-pinned-toolchain: $file names no one channel" >&2
    exit 1
fi

listed=$(rustup toolchain list --quiet)
for toolchain in $listed; do
    case $toolchain in
    "("*) ;;
    "$pin"-*) echo "only-the-pinned-toolchain: keeps $toolchain" ;;
    *)
        echo "only-the-pinned-toolchain: uninstalls $toolchain"
        rustup toolchain uninstall "$toolchain"
        ;;
    esac
done

left=$(rustup toolchain list --quiet)
kept=0
for toolchain in $left; do
    case $toolchain in
    "("*) ;;
    "$pin"-*) kept=$((kept + 1)) ;;
    *)
        echo "only-the-pinned-toolchain: $toolchain is still installed" >&2
        exit 1
        ;;
    esac
done
if [ "$kept" -ne 1 ]; then
    echo "only-the-pinned-toolchain: $kept toolchain(s) of the pin $pin installed, want one" >&2
    exit 1
fi
