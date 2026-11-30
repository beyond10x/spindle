#!/bin/sh
# Adversarial cases for scripts/release-linux-binary.sh, the Containerfile and the target lists of
# .github/workflows/release.yml (story:release-linux-glibc-floor-and-musl,
# story:spindle-image-published). POSIX sh; run as
# `sh scripts/release-linux-binary.adversary-test.sh`. The checked tools (objdump, file, readelf,
# docker, curl) are stubs that print recorded output, so no case builds, pulls, pushes or runs an
# image or reaches a registry; the stubs sit in a PATH of their own, so a case can also take a
# tool away.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
subject=${RELEASE_LINUX_BINARY:-$root/scripts/release-linux-binary.sh}
workflow=${RELEASE_WORKFLOW:-$root/.github/workflows/release.yml}
containerfile=${RELEASE_CONTAINERFILE:-$root/Containerfile}
work=$root/target/release-linux-binary-adversary
rm -rf "$work"
mkdir -p "$work/rec" "$work/tools" "$work/tmp"
# The image check makes its secret under TMPDIR; keep it in this run's directory, and let it give up
# after two attempts with a sleep that returns at once.
TMPDIR=$work/tmp
RELEASE_IMAGE_ATTEMPTS=2
export TMPDIR RELEASE_IMAGE_ATTEMPTS

failures=0
cases=0
shell=$(command -v sh)

fail() {
    echo "release-linux-binary-adversary: FAIL: $*" >&2
    failures=$((failures + 1))
}

# The plain tools the subject and the stubs call, without any of the checked ones.
for tool in grep sed sort tail head dirname basename cat cp tr od mktemp mkdir chmod rm; do
    ln -s "$(command -v "$tool")" "$work/tools/$tool"
done

stub() {
    name=$1
    body=$2
    printf '#!%s\n%s\n' "$shell" "$body" >"$work/tools/$name"
    chmod 755 "$work/tools/$name"
}

stub objdump "case \$1 in -T) cat '$work/rec/objdump-T' ;; -p) cat '$work/rec/objdump-p' ;; *) exit 2 ;; esac"
stub file "cat '$work/rec/file'"
stub readelf "case \$1 in --program-headers) cat '$work/rec/phdrs' ;; --dynamic) cat '$work/rec/dynamic' ;; *) exit 2 ;; esac"
# docker: a foreground `run` records its arguments in docker-args and answers docker-out with the
# status in docker-status; every other call is appended to docker-log and answered from its own
# recording. A detached `run` keeps a copy of the secret mounted at /spindle/secret, so a case can
# compare it with the header curl was given.
printf '#!%s\nrec=%s\n' "$shell" "$work/rec" >"$work/tools/docker"
cat >>"$work/tools/docker" <<'STUB'
printf '%s\n' "$*" >>"$rec/docker-log"
case "$1 $2" in
    "run --detach")
        for arg in "$@"; do
            case $arg in *:/spindle/secret:ro) cp "${arg%%:*}/secret" "$rec/secret-seen" ;; esac
        done
        cat "$rec/run-id"
        exit "$(cat "$rec/run-status")"
        ;;
    "port "*) cat "$rec/port-out"; exit "$(cat "$rec/port-status")" ;;
    "rm "*) printf '%s\n' "$*" >>"$rec/removed"; exit 0 ;;
    "logs "*) echo "recorded container log"; exit 0 ;;
    "image inspect") cat "$rec/user-out"; exit "$(cat "$rec/user-status")" ;;
    "buildx imagetools") cat "$rec/raw"; exit "$(cat "$rec/raw-status")" ;;
esac
printf '%s\n' "$*" >"$rec/docker-args"
cat "$rec/docker-out"
exit "$(cat "$rec/docker-status")"
STUB
chmod 755 "$work/tools/docker"

# curl: answers curl-<route>-with when given a header file (`--header @<file>`, kept as
# header-seen) and curl-<route>-without otherwise, <route> being live, livez, readyz or seed by
# the URL's path, with the status in curl-status.
printf '#!%s\nrec=%s\n' "$shell" "$work/rec" >"$work/tools/curl"
cat >>"$work/tools/curl" <<'STUB'
printf '%s\n' "$*" >>"$rec/curl-log"
with=without
route=other
for arg in "$@"; do
    case $arg in
        @*) cp "${arg#@}" "$rec/header-seen"; with=with ;;
        http://*/__spindle/live) route=live ;;
        http://*/livez) route=livez ;;
        http://*/readyz) route=readyz ;;
        http://*/__spindle/seed) route=seed ;;
    esac
done
cat "$rec/curl-$route-$with"
exit "$(cat "$rec/curl-status")"
STUB
chmod 755 "$work/tools/curl"
stub sleep ":"

bin=$work/b10x-spindle
printf 'not a real binary; the stubs answer for it\n' >"$bin"

# Runs the subject with only the stub tools on PATH; prints its exit status.
run() {
    set +e
    PATH=$work/tools "$shell" "$subject" "$@" >"$work/out" 2>"$work/err"
    status=$?
    set -e
    echo "$status"
}

expect() {
    want=$1
    label=$2
    shift 2
    cases=$((cases + 1))
    got=$(run "$@")
    case $want in
        pass) [ "$got" -eq 0 ] || fail "$label: refused ($got): $(cat "$work/err")" ;;
        refuse)
            # A refusal exits 1 and says so; exit 2 is the usage line of a mode the script lacks.
            [ "$got" -eq 1 ] && grep -q '^release-linux-binary: refused: ' "$work/err" ||
                fail "$label: not refused (exit $got): $(cat "$work/out" "$work/err")"
            ;;
    esac
}

dynsym() {
    {
        printf '%s:     file format elf64-x86-64\n\nDYNAMIC SYMBOL TABLE:\n' "$bin"
        for v in "$@"; do
            printf '0000000000000000      DF *UND*\t0000000000000000 (GLIBC_%s) sym_%s\n' "$v" "$v"
        done
    } >"$work/rec/objdump-T"
}

verneed() {
    {
        printf 'Version References:\n  required from libc.so.6:\n'
        for v in "$@"; do
            printf '    0x00000000 0x00 00 %s\n' "$v"
        done
    } >"$work/rec/objdump-p"
}

# --- glibc-floor -----------------------------------------------------------------------------

dynsym 2.2.5 2.3.4 2.14 2.17
verneed GLIBC_2.2.5 GLIBC_2.3.4 GLIBC_2.14 GLIBC_2.17
expect pass "glibc-floor: newest GLIBC_2.17 is on the 2.17 floor" glibc-floor "$bin" 2.17
grep -Fq "newest GLIBC_ symbol version 2.17, floor 2.17" "$work/out" ||
    fail "glibc-floor: the pass line does not name 2.17 as the newest version: $(cat "$work/out")"
cases=$((cases + 1))

dynsym 2.2.5 2.18
verneed GLIBC_2.2.5 GLIBC_2.18
expect refuse "glibc-floor: GLIBC_2.18 is one above the 2.17 floor" glibc-floor "$bin" 2.17
grep -Fq "GLIBC_2.18" "$work/err" || fail "glibc-floor: the refusal does not name GLIBC_2.18: $(cat "$work/err")"
cases=$((cases + 1))

dynsym 2.2.5 2.34 2.39
verneed GLIBC_2.2.5 GLIBC_2.34 GLIBC_2.39
expect refuse "glibc-floor: GLIBC_2.39, the version 0.21.0 needed" glibc-floor "$bin" 2.17

: >"$work/rec/objdump-T"
expect refuse "glibc-floor: objdump prints nothing" glibc-floor "$bin" 2.17

mv "$work/tools/objdump" "$work/objdump.away"
dynsym 2.2.5
expect refuse "glibc-floor: no objdump on PATH" glibc-floor "$bin" 2.17
mv "$work/objdump.away" "$work/tools/objdump"

expect refuse "glibc-floor: no such binary" glibc-floor "$work/missing" 2.17

# A binary linked with packed relative relocations (-z pack-relative-relocs) needs
# GLIBC_ABI_DT_RELR, which only glibc 2.36 and newer define. It is a version reference with no
# symbol, so objdump -T does not show it; ld.so still refuses the binary on an older glibc:
#   /release/ls: /lib/x86_64-linux-gnu/libc.so.6: version `GLIBC_ABI_DT_RELR' not found
# (ubuntu 22.04, glibc 2.35). The floor check must refuse it.
dynsym 2.2.5 2.3.4 2.17
verneed GLIBC_ABI_DT_RELR GLIBC_2.2.5 GLIBC_2.3.4 GLIBC_2.17
expect refuse "glibc-floor: a binary that needs GLIBC_ABI_DT_RELR (glibc 2.36) passes the 2.17 floor" \
    glibc-floor "$bin" 2.17

# The same with a real binary of this host, when one needs GLIBC_ABI_DT_RELR: at the floor of its
# newest numbered GLIBC_ version the check must still refuse it.
for host_bin in /usr/bin/true /usr/bin/cat /usr/bin/ls; do
    command -v objdump >/dev/null 2>&1 || break
    [ -f "$host_bin" ] || continue
    objdump -p "$host_bin" 2>/dev/null | grep -q GLIBC_ABI_DT_RELR || continue
    newest=$(objdump -T "$host_bin" 2>/dev/null | grep -o 'GLIBC_[0-9][0-9.]*' | sed 's/^GLIBC_//' | sort -u -V | tail -n 1)
    [ -n "$newest" ] || continue
    cases=$((cases + 1))
    if sh "$subject" glibc-floor "$host_bin" "$newest" >/dev/null 2>&1; then
        fail "glibc-floor: $host_bin needs GLIBC_ABI_DT_RELR (glibc 2.36) and passes the $newest floor"
    fi
    break
done

# --- static ----------------------------------------------------------------------------------

static_ok() {
    printf '%s\n' "$1" >"$work/rec/file"
    printf 'Program Headers:\n  Type           Offset   VirtAddr\n  LOAD           0x000000 0x0000000000400000\n  GNU_STACK      0x000000 0x0000000000000000\n' >"$work/rec/phdrs"
    printf '\nThere is no dynamic section in this file.\n' >"$work/rec/dynamic"
}

static_ok "ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped"
expect pass "static: statically linked, no INTERP, no NEEDED" static "$bin"

static_ok "ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), static-pie linked, stripped"
printf 'Dynamic section at offset 0x12bbe8 contains 28 entries:\n 0x000000000000000c (INIT)               0x1000\n' >"$work/rec/dynamic"
expect pass "static: static-pie linked with a dynamic section and no NEEDED" static "$bin"

static_ok "ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), dynamically linked, interpreter /lib/ld-musl-x86_64.so.1, stripped"
expect refuse "static: a dynamic musl binary" static "$bin"

static_ok "ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped"
printf 'Program Headers:\n  INTERP         0x000318 0x0000000000000318\n      [Requesting program interpreter: /lib/ld-musl-x86_64.so.1]\n' >"$work/rec/phdrs"
expect refuse "static: file says static, readelf shows INTERP" static "$bin"

static_ok "ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped"
printf ' 0x0000000000000001 (NEEDED)             Shared library: [libc.musl-x86_64.so.1]\n' >"$work/rec/dynamic"
expect refuse "static: file says static, readelf shows NEEDED" static "$bin"

static_ok "ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), dynamically linked, interpreter /lib64/ld-linux-x86-64.so.2"
mv "$work/tools/file" "$work/file.away"
expect refuse "static: no file on PATH" static "$bin"
mv "$work/file.away" "$work/tools/file"

# Without readelf the INTERP and NEEDED checks read nothing and the row passes on file(1) alone.
static_ok "ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, stripped"
printf 'Program Headers:\n  INTERP         0x000318 0x0000000000000318\n' >"$work/rec/phdrs"
printf ' 0x0000000000000001 (NEEDED)             Shared library: [libc.so.6]\n' >"$work/rec/dynamic"
mv "$work/tools/readelf" "$work/readelf.away"
expect refuse "static: no readelf on PATH (the INTERP and NEEDED checks read nothing)" static "$bin"
mv "$work/readelf.away" "$work/tools/readelf"

# --- runs-in ---------------------------------------------------------------------------------

digest=f59abe656b692d901e184be3445e084786602108599d2a51d229c0f5a48c71bf
image="alpine:3.24.4@sha256:$digest"

printf 'b10x-spindle 0.22.0\n' >"$work/rec/docker-out"
echo 0 >"$work/rec/docker-status"
rm -f "$work/rec/docker-args"
expect pass "runs-in: the binary answers the expected line" runs-in "$image" "$bin" "b10x-spindle 0.22.0"
grep -Fq -- "--network none" "$work/rec/docker-args" ||
    fail "runs-in: docker ran without --network none: $(cat "$work/rec/docker-args")"
grep -Fq "$image" "$work/rec/docker-args" ||
    fail "runs-in: docker did not run the pinned image: $(cat "$work/rec/docker-args")"
cases=$((cases + 2))

expect refuse "runs-in: the binary answers another version" runs-in "$image" "$bin" "b10x-spindle 0.21.0"

echo 1 >"$work/rec/docker-status"
expect refuse "runs-in: the container exits non-zero" runs-in "$image" "$bin" "b10x-spindle 0.22.0"
echo 0 >"$work/rec/docker-status"

: >"$work/rec/docker-out"
expect refuse "runs-in: the binary prints nothing" runs-in "$image" "$bin" "b10x-spindle 0.22.0"
printf 'b10x-spindle 0.22.0\n' >"$work/rec/docker-out"

for unpinned in alpine:3.24.4 "alpine@sha256:abc" "alpine@sha256:$(printf '%s' "$digest" | tr 'a-f' 'A-F')" \
    "alpine@sha256:${digest}0" "alpine@sha512:$digest"; do
    rm -f "$work/rec/docker-args"
    expect refuse "runs-in: image $unpinned" runs-in "$unpinned" "$bin" "b10x-spindle 0.22.0"
    [ ! -e "$work/rec/docker-args" ] || fail "runs-in: docker ran the image $unpinned that is not pinned"
done

mv "$work/tools/docker" "$work/docker.away"
expect refuse "runs-in: no docker on PATH" runs-in "$image" "$bin" "b10x-spindle 0.22.0"
mv "$work/docker.away" "$work/tools/docker"

# --- containerfile ---------------------------------------------------------------------------
# adversary_containerfile_is_pinned_nonroot_copy_only: the image's recipe pins its base by digest,
# copies the binary in, runs as a numeric user other than 0 with b10x-spindle as the entrypoint,
# and runs nothing while it is built.

base="gcr.io/distroless/cc-debian12:nonroot@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f"
recipe() {
    printf '%s\n' "$@" >"$work/Containerfile"
}
good_recipe() {
    recipe "FROM $base" 'LABEL org.opencontainers.image.source="https://github.com/beyond10x/spindle"' \
        'COPY --chmod=0555 b10x-spindle /b10x-spindle' 'USER 65532:65532' 'ENTRYPOINT ["/b10x-spindle"]'
}

expect pass "adversary_containerfile_is_pinned_nonroot_copy_only: the repository's Containerfile" \
    containerfile "$containerfile"
good_recipe
expect pass "adversary_containerfile_is_pinned_nonroot_copy_only: a pinned, numeric, copy-only recipe" \
    containerfile "$work/Containerfile"

recipe "FROM gcr.io/distroless/cc-debian12:nonroot" 'COPY b10x-spindle /b10x-spindle' 'USER 65532' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: FROM by tag" containerfile "$work/Containerfile"
recipe "FROM gcr.io/distroless/cc-debian12@sha256:abc" 'COPY b10x-spindle /b10x-spindle' 'USER 65532' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: FROM by a short digest" containerfile "$work/Containerfile"
recipe "FROM $base AS base" 'COPY b10x-spindle /b10x-spindle' 'USER 65532' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: a named stage" containerfile "$work/Containerfile"
recipe "FROM $base" "FROM $base" 'COPY b10x-spindle /b10x-spindle' 'USER 65532' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: two FROM" containerfile "$work/Containerfile"
recipe 'COPY b10x-spindle /b10x-spindle' 'USER 65532' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: no FROM" containerfile "$work/Containerfile"
for user in 0 0:0 00 root nonroot 65532:0 '' 65532:nonroot 65532: :65532; do
    recipe "FROM $base" 'COPY b10x-spindle /b10x-spindle' "USER $user" 'ENTRYPOINT ["/b10x-spindle"]'
    expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: USER '$user'" containerfile "$work/Containerfile"
done
recipe "FROM $base" 'COPY b10x-spindle /b10x-spindle' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: no USER, so root" containerfile "$work/Containerfile"
recipe "FROM $base" 'COPY b10x-spindle /b10x-spindle' 'USER 65532' 'USER 0' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: a second USER 0" containerfile "$work/Containerfile"
for instruction in 'RUN ["/b10x-spindle", "--version"]' 'RUN true' 'run true' 'ADD https://example.org/x /x' \
    'COPY --from=busybox /bin/sh /bin/sh' 'ARG BASE' 'ONBUILD RUN true' 'SHELL ["/bin/sh", "-c"]' \
    '  RUN true' 'LABEL a=b \' '# syntax=docker/dockerfile:1' '#escape=`'; do
    good_recipe
    printf '%s\n' "$instruction" >>"$work/Containerfile"
    expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: $instruction" containerfile "$work/Containerfile"
done
for entrypoint in 'ENTRYPOINT ["/bin/sh"]' 'ENTRYPOINT /b10x-spindle' 'ENTRYPOINT ["/b10x-spindle", "run"]'; do
    recipe "FROM $base" 'COPY b10x-spindle /b10x-spindle' 'USER 65532' "$entrypoint"
    expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: $entrypoint" containerfile "$work/Containerfile"
done
recipe "FROM $base" 'COPY b10x-spindle /b10x-spindle' 'USER 65532'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: no ENTRYPOINT" containerfile "$work/Containerfile"
recipe "FROM $base" 'USER 65532' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: nothing copied" containerfile "$work/Containerfile"
expect refuse "adversary_containerfile_is_pinned_nonroot_copy_only: no such file" containerfile "$work/missing"

# --- image-version ---------------------------------------------------------------------------
# adversary_image_version_refuses_another_version: the image's entrypoint answers --version with
# the release's version, with no network and a read-only root.

checked=spindle-check:linux-arm64
printf 'b10x-spindle 0.26.0\n' >"$work/rec/docker-out"
echo 0 >"$work/rec/docker-status"
rm -f "$work/rec/docker-args"
expect pass "adversary_image_version_refuses_another_version: the image answers the release's version" \
    image-version "$checked" "b10x-spindle 0.26.0"
cases=$((cases + 1))
[ "$(cat "$work/rec/docker-args" 2>/dev/null)" = "run --rm --network none --read-only $checked --version" ] ||
    fail "image-version: docker did not run the image's own entrypoint with --version, no network and a read-only root: $(cat "$work/rec/docker-args" 2>/dev/null)"
for other in "b10x-spindle 0.25.0" "b10x-spindle 0.26.0-rc.1" "b10x-spindle" "0.26.0"; do
    expect refuse "adversary_image_version_refuses_another_version: the image answers, the release wants '$other'" \
        image-version "$checked" "$other"
done
printf 'b10x-spindle 0.25.0\nb10x-spindle 0.26.0\n' >"$work/rec/docker-out"
expect refuse "adversary_image_version_refuses_another_version: the release's version on the second line only" \
    image-version "$checked" "b10x-spindle 0.26.0"
: >"$work/rec/docker-out"
expect refuse "adversary_image_version_refuses_another_version: the image prints nothing" \
    image-version "$checked" "b10x-spindle 0.26.0"
printf 'b10x-spindle 0.26.0\n' >"$work/rec/docker-out"
echo 127 >"$work/rec/docker-status"
expect refuse "adversary_image_version_refuses_another_version: the entrypoint does not run" \
    image-version "$checked" "b10x-spindle 0.26.0"
echo 0 >"$work/rec/docker-status"
mv "$work/tools/docker" "$work/docker.away"
expect refuse "adversary_image_version_refuses_another_version: no docker on PATH" \
    image-version "$checked" "b10x-spindle 0.26.0"
mv "$work/docker.away" "$work/tools/docker"

# --- image-user ------------------------------------------------------------------------------
# adversary_image_user_refuses_root: the image's configured user is a numeric UID other than 0.

echo 0 >"$work/rec/user-status"
for user in 65532 65532:65532 1000; do
    printf '%s\n' "$user" >"$work/rec/user-out"
    expect pass "adversary_image_user_refuses_root: the image runs as '$user'" image-user "$checked"
done
cases=$((cases + 1))
grep -Fqx "image inspect --format {{.Config.User}} $checked" "$work/rec/docker-log" ||
    fail "image-user: docker did not read the image's configured user: $(cat "$work/rec/docker-log")"
for user in '' 0 0:0 000 root nonroot 0:65532 65532:0 65532:root 'root:65532' ' 65532' -1; do
    printf '%s\n' "$user" >"$work/rec/user-out"
    expect refuse "adversary_image_user_refuses_root: the image runs as '$user'" image-user "$checked"
done
printf '65532\n' >"$work/rec/user-out"
echo 1 >"$work/rec/user-status"
expect refuse "adversary_image_user_refuses_root: docker cannot inspect the image" image-user "$checked"
echo 0 >"$work/rec/user-status"

# --- image-answers ---------------------------------------------------------------------------
# adversary_image_answers_off_container: `run` in the container listens on 0.0.0.0 with a trusted
# caller header and secret, and requests sent to the published port from outside the container
# are answered: the probes /__spindle/live, /livez and /readyz 200 without the secret, as a
# Kubernetes httpGet probe sends them, and /__spindle/seed 403 without it and 200 with it.

spec=$work/spec
mkdir -p "$spec"
environment=$work/laptop.toml
printf 'format = "spindle-environment/1"\n' >"$environment"
# answer <route> <with|without> <status>: what curl answers for that route.
answer() {
    printf '%s' "$3" >"$work/rec/curl-$1-$2"
}
answers_ok() {
    printf 'c0ffee\n' >"$work/rec/run-id"
    echo 0 >"$work/rec/run-status"
    printf '127.0.0.1:49153\n' >"$work/rec/port-out"
    echo 0 >"$work/rec/port-status"
    answer live without 200
    answer live with 200
    answer livez without 200
    answer livez with 200
    answer readyz without 200
    answer readyz with 200
    answer seed without 403
    answer seed with 200
    echo 0 >"$work/rec/curl-status"
    rm -f "$work/rec/docker-log" "$work/rec/curl-log" "$work/rec/removed" "$work/rec/secret-seen" "$work/rec/header-seen"
}

answers_ok
expect pass "adversary_image_answers_off_container: the probes 200 without the secret, the seed 403 without and 200 with" \
    image-answers "$checked" "$spec" "$environment"
started=$(grep '^run --detach' "$work/rec/docker-log" || true)
for want in "--publish 127.0.0.1::8080" "$checked run /spindle/spec --environment /spindle/environment.toml" \
    "--address 0.0.0.0 --port 8080" "--trusted-caller-header Spindle-Caller" \
    "--trusted-caller-secret /spindle/secret/secret" "--volume $spec:/spindle/spec:ro" \
    "--volume $environment:/spindle/environment.toml:ro" "--read-only"; do
    cases=$((cases + 1))
    case $started in
        *"$want"*) ;;
        *) fail "image-answers: the container was not started with '$want': $started" ;;
    esac
done
cases=$((cases + 1))
[ -s "$work/rec/secret-seen" ] && [ -s "$work/rec/header-seen" ] &&
    [ "$(cat "$work/rec/header-seen")" = "Spindle-Proxy-Secret: $(cat "$work/rec/secret-seen")" ] ||
    fail "image-answers: the request did not carry the secret the container was given"
for path in /__spindle/live /livez /readyz /__spindle/seed; do
    cases=$((cases + 1))
    grep -Eq "http://127\.0\.0\.1:49153$path( |\$)" "$work/rec/curl-log" ||
        fail "image-answers: no request for $path went to the published port: $(cat "$work/rec/curl-log")"
done
cases=$((cases + 1))
[ -z "$(grep -E '/__spindle/live( |$)|/livez( |$)|/readyz( |$)' "$work/rec/curl-log" | grep -F -- '--header')" ] ||
    fail "image-answers: a probe was sent with the secret: $(cat "$work/rec/curl-log")"
cases=$((cases + 1))
[ "$(grep -F '/__spindle/seed' "$work/rec/curl-log" | grep -c -F -- '--header')" -eq 1 ] ||
    fail "image-answers: the seed was not asked once with the secret: $(cat "$work/rec/curl-log")"
cases=$((cases + 1))
grep -Fqx "rm --force c0ffee" "$work/rec/removed" 2>/dev/null ||
    fail "image-answers: the container was not removed"
cases=$((cases + 1))
[ -z "$(ls "$work/tmp")" ] || fail "image-answers: the secret's directory was left behind: $(ls "$work/tmp")"

answers_ok
answer live without 403
expect refuse "adversary_image_answers_off_container: /__spindle/live answers 403 without the secret" \
    image-answers "$checked" "$spec" "$environment"
cases=$((cases + 1))
grep -Fqx "rm --force c0ffee" "$work/rec/removed" 2>/dev/null ||
    fail "image-answers: the container of a refused check was not removed"
cases=$((cases + 1))
[ -z "$(ls "$work/tmp")" ] || fail "image-answers: a refused check left the secret's directory behind"

answers_ok
answer livez without 404
expect refuse "adversary_image_answers_off_container: /livez is not served" \
    image-answers "$checked" "$spec" "$environment"

answers_ok
answer livez without 403
expect refuse "adversary_image_answers_off_container: /livez answers 403 without the secret" \
    image-answers "$checked" "$spec" "$environment"

for broken in 404 403 503 000; do
    answers_ok
    answer readyz without "$broken"
    expect refuse "adversary_image_answers_off_container: /readyz answers '$broken' without the secret" \
        image-answers "$checked" "$spec" "$environment"
done

answers_ok
answer seed without 200
expect refuse "adversary_image_answers_off_container: /__spindle/seed answers without the secret" \
    image-answers "$checked" "$spec" "$environment"

answers_ok
answer seed with 403
expect refuse "adversary_image_answers_off_container: /__spindle/seed refused with the secret" \
    image-answers "$checked" "$spec" "$environment"

answers_ok
for route in live livez readyz seed; do
    answer "$route" with 000
    answer "$route" without 000
done
echo 7 >"$work/rec/curl-status"
expect refuse "adversary_image_answers_off_container: nothing listens on the published port" \
    image-answers "$checked" "$spec" "$environment"
cases=$((cases + 1))
[ "$(grep -c '' "$work/rec/curl-log")" -eq "$RELEASE_IMAGE_ATTEMPTS" ] ||
    fail "image-answers: tried $(grep -c '' "$work/rec/curl-log") times, not $RELEASE_IMAGE_ATTEMPTS"

answers_ok
echo 125 >"$work/rec/run-status"
expect refuse "adversary_image_answers_off_container: the container does not start" \
    image-answers "$checked" "$spec" "$environment"

for published in "" "0.0.0.0" "127.0.0.1:http"; do
    answers_ok
    printf '%s\n' "$published" >"$work/rec/port-out"
    expect refuse "adversary_image_answers_off_container: docker port answers '$published'" \
        image-answers "$checked" "$spec" "$environment"
done

answers_ok
expect refuse "adversary_image_answers_off_container: no such specification" \
    image-answers "$checked" "$work/missing" "$environment"
expect refuse "adversary_image_answers_off_container: no such environment" \
    image-answers "$checked" "$spec" "$work/missing.toml"

answers_ok
mv "$work/tools/curl" "$work/curl.away"
expect refuse "adversary_image_answers_off_container: no curl on PATH" \
    image-answers "$checked" "$spec" "$environment"
mv "$work/curl.away" "$work/tools/curl"

# --- manifest-list ---------------------------------------------------------------------------
# adversary_manifest_list_needs_both_architectures: the digest in IMAGES resolves to a manifest
# list holding linux/amd64 and linux/arm64, nothing else.

listed=ghcr.io/beyond10x/spindle:0.26.0@sha256:9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
entry() {
    printf '    {\n      "mediaType": "application/vnd.oci.image.manifest.v1+json",\n      "digest": "sha256:%s",\n      "size": 1000,\n      "platform": {\n        "os": "%s",\n        "architecture": "%s"%s\n      }\n    }' \
        "$(printf '%064d' "$1")" "$2" "$3" "$4"
}
index() {
    media=$1
    shift
    {
        printf '{\n  "schemaVersion": 2,\n  "mediaType": "%s",\n  "manifests": [\n' "$media"
        separator=""
        for platform in "$@"; do
            printf '%s' "$separator"
            n=$((${n:-0} + 1))
            os=${platform%%/*}
            rest=${platform#*/}
            arch=${rest%%/*}
            variant=""
            [ "$rest" = "$arch" ] || variant=",
        \"variant\": \"${rest#*/}\""
            entry "$n" "$os" "$arch" "$variant"
            separator=",
"
        done
        printf '\n  ]\n}'
    } >"$work/rec/raw"
}
oci=application/vnd.oci.image.index.v1+json
echo 0 >"$work/rec/raw-status"

index "$oci" linux/amd64 linux/arm64
rm -f "$work/rec/docker-log"
expect pass "adversary_manifest_list_needs_both_architectures: an OCI index of amd64 and arm64" manifest-list "$listed"
cases=$((cases + 1))
grep -Fqx "buildx imagetools inspect --raw $listed" "$work/rec/docker-log" ||
    fail "manifest-list: docker did not read the pinned list: $(cat "$work/rec/docker-log")"
index application/vnd.docker.distribution.manifest.list.v2+json linux/arm64/v8 linux/amd64
expect pass "adversary_manifest_list_needs_both_architectures: a Docker list of arm64/v8 and amd64" manifest-list "$listed"
printf '%s' "$(tr -d ' \n' <"$work/rec/raw")" >"$work/rec/raw"
expect pass "adversary_manifest_list_needs_both_architectures: the same list without whitespace" manifest-list "$listed"
printf '%s\n' '{"schemaVersion":2,"mediaType":"application/vnd.docker.distribution.manifest.list.v2+json","manifests":[{"mediaType":"application/vnd.docker.distribution.manifest.v2+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000001","size":1,"platform":{"architecture":"arm64","os":"linux","variant":"v8"}},{"mediaType":"application/vnd.docker.distribution.manifest.v2+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000002","size":1,"platform":{"architecture":"amd64","os":"linux"}}]}' >"$work/rec/raw"
expect pass "adversary_manifest_list_needs_both_architectures: architecture named before os" manifest-list "$listed"

for platforms in "linux/amd64" "linux/arm64" "linux/amd64 linux/amd64" "linux/amd64 linux/arm64 linux/arm/v7" \
    "linux/amd64 linux/arm64 unknown/unknown" "linux/amd64 darwin/arm64" ""; do
    # shellcheck disable=SC2086
    index "$oci" $platforms
    expect refuse "adversary_manifest_list_needs_both_architectures: a list of '$platforms'" manifest-list "$listed"
done
index "$oci" linux/amd64 linux/arm64
printf '%s\n' '{"schemaVersion":2,"mediaType":"application/vnd.oci.image.index.v1+json","manifests":[{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000001","size":1,"platform":{"os":"linux","architecture":"amd64"}},{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000002","size":1,"platform":{"os":"linux","architecture":"arm64"}},{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000003","size":1}]}' >"$work/rec/raw"
expect refuse "adversary_manifest_list_needs_both_architectures: a third entry with no platform" manifest-list "$listed"
printf '%s\n' '{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000001","size":1,"platform":{"os":"linux","architecture":"amd64"}},"layers":[{"mediaType":"application/vnd.oci.image.layer.v1.tar+gzip","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000002","size":1,"platform":{"os":"linux","architecture":"arm64"}}]}' >"$work/rec/raw"
expect refuse "adversary_manifest_list_needs_both_architectures: one image's manifest, not a list" manifest-list "$listed"

index "$oci" linux/amd64 linux/arm64
echo 1 >"$work/rec/raw-status"
expect refuse "adversary_manifest_list_needs_both_architectures: the digest resolves to nothing" manifest-list "$listed"
echo 0 >"$work/rec/raw-status"
for unpinned in ghcr.io/beyond10x/spindle:0.26.0 "ghcr.io/beyond10x/spindle@sha256:abc" \
    "ghcr.io/beyond10x/spindle@sha256:$(printf '%064d' 0 | tr '0' 'A')"; do
    rm -f "$work/rec/docker-log"
    expect refuse "adversary_manifest_list_needs_both_architectures: $unpinned is not pinned" manifest-list "$unpinned"
    cases=$((cases + 1))
    [ ! -e "$work/rec/docker-log" ] || fail "manifest-list: docker read $unpinned, which is not pinned"
done

# Given the two checked images' digests, each platform's entry must name its own.
d1=sha256:$(printf '%064d' 1)
d2=sha256:$(printf '%064d' 2)
d3=sha256:$(printf '%064d' 3)
printf '{"schemaVersion":2,"mediaType":"%s","manifests":[{"mediaType":"m","digest":"%s","size":1,"platform":{"os":"linux","architecture":"amd64"}},{"mediaType":"m","digest":"%s","size":1,"annotations":{"a":"b"},"platform":{"architecture":"arm64","os":"linux","variant":"v8"}}],"annotations":{"c":"d"}}' \
    "$oci" "$d1" "$d2" >"$work/rec/raw"
expect pass "adversary_manifest_list_needs_both_architectures: each platform names its checked image" \
    manifest-list "$listed" "$d1" "$d2"
for pair in "$d2 $d1" "$d1 $d3" "$d3 $d2" "$d1 $d1" "$d1 ${d2%?}" "$d1 sha512:${d2#sha256:}"; do
    # shellcheck disable=SC2086
    expect refuse "adversary_manifest_list_needs_both_architectures: the checked images are '$pair'" \
        manifest-list "$listed" $pair
done

# --- images-line -----------------------------------------------------------------------------
# adversary_images_line_is_pinned: IMAGES holds one line, the release's image by tag and digest.

repository=ghcr.io/beyond10x/spindle
hex=9dac0a79194e45a7da0158a9c6da57b217585af0786db3845d1f0ec1a0dd182f
printf '%s:0.26.0@sha256:%s\n' "$repository" "$hex" >"$work/IMAGES"
expect pass "adversary_images_line_is_pinned: the image by tag and digest" images-line "$work/IMAGES" "$repository" 0.26.0
cases=$((cases + 1))
grep -Fq "$repository:0.26.0@sha256:$hex" "$work/out" || fail "images-line: the pass line does not name the image: $(cat "$work/out")"
for line in "$repository:0.26.0" "$repository@sha256:$hex" "$repository:0.25.0@sha256:$hex" \
    "ghcr.io/beyond10x/other:0.26.0@sha256:$hex" "$repository:0.26.0@sha256:${hex%?}" "$repository:0.26.0@sha256:${hex}0" \
    "$repository:0.26.0@sha256:$(printf '%s' "$hex" | tr 'a-f' 'A-F')" "$repository:0.26.0@sha512:$hex" \
    "$repository:0.26.0@sha256:$hex " " $repository:0.26.0@sha256:$hex" "$repository:0.26.0@sha256:null" ""; do
    printf '%s\n' "$line" >"$work/IMAGES"
    expect refuse "adversary_images_line_is_pinned: IMAGES holds '$line'" images-line "$work/IMAGES" "$repository" 0.26.0
done
printf '%s:0.26.0@sha256:%s\n%s:0.26.0@sha256:%s\n' "$repository" "$hex" "$repository" "$hex" >"$work/IMAGES"
expect refuse "adversary_images_line_is_pinned: IMAGES holds the line twice" images-line "$work/IMAGES" "$repository" 0.26.0
: >"$work/IMAGES"
expect refuse "adversary_images_line_is_pinned: IMAGES is empty" images-line "$work/IMAGES" "$repository" 0.26.0
expect refuse "adversary_images_line_is_pinned: no IMAGES" images-line "$work/missing" "$repository" 0.26.0

# --- the workflow's target lists -------------------------------------------------------------

# The rows of one job's matrix: the `- target:` lines between the job's key and the next job's.
job() {
    sed -n "/^  $1:\$/,/^  [a-z][a-z-]*:\$/p" "$workflow"
}
matrix=$(job build | sed -n 's/^ *- target: *//p' | sort)
lists=$(sed -n 's/^ *targets="\(.*\)"$/\1/p' "$workflow")
cases=$((cases + 1))
[ "$(printf '%s\n' "$lists" | wc -l)" -eq 3 ] || fail "release.yml: expected the sbom, sign and kpi target lists, found: $lists"
printf '%s\n' "$lists" | while IFS= read -r list; do
    [ "$(printf '%s\n' $list | sort)" = "$matrix" ] || {
        echo "release-linux-binary-adversary: FAIL: release.yml: a target list ($list) is not the build matrix ($(echo $matrix))" >&2
        exit 1
    }
done || failures=$((failures + 1))
count=$(printf '%s\n' "$matrix" | wc -l | tr -d ' ')
cases=$((cases + 1))
grep -Fq "\"cdx:rustc:sbom:target:triple\")] | length) == $count" "$workflow" ||
    fail "release.yml: the SBOM count of target triples is not $count, the number of build rows"
cases=$((cases + 1))
grep -Fq 'name: b10x-spindle-${{ needs.provenance.outputs.version }}-${{ matrix.target }}.tar.gz' "$workflow" &&
    grep -Fq 'pattern: b10x-spindle-*.tar.gz' "$workflow" ||
    fail "release.yml: the build artifact name and the publish download pattern no longer match"

# --- the workflow's image jobs ---------------------------------------------------------------

# The image and image-push jobs build one image per gnu row of the build matrix, on that row's
# platform.
gnu=$(printf '%s\n' "$matrix" | grep -- '-unknown-linux-gnu$' || true)
for name in image image-push; do
    rows=$(job "$name" | sed -n 's/^ *- target: *//p' | sort)
    cases=$((cases + 1))
    [ -n "$gnu" ] && [ "$rows" = "$gnu" ] ||
        fail "release.yml: the $name job's rows ($(printf '%s' "$rows" | tr '\n' ' ')) are not the build matrix's gnu rows ($(printf '%s' "$gnu" | tr '\n' ' '))"
    cases=$((cases + 1))
    pairs=$(job "$name" | sed -n 's/^ *- target: *//p; s/^ *platform: *//p' | paste - - | sort)
    [ "$pairs" = "$(printf 'aarch64-unknown-linux-gnu\tlinux/arm64\nx86_64-unknown-linux-gnu\tlinux/amd64')" ] ||
        fail "release.yml: the $name job's platforms do not match its targets: $pairs"
done

# adversary_no_push_from_a_pull_request: the image job, which runs on a pull request, holds no
# package scope and neither logs in nor pushes; image-push and image-manifest, the two jobs that
# hold packages: write, run on no pull request.
cases=$((cases + 1))
! job image | grep -Eq 'packages:|docker login|push=true|--push|imagetools create' ||
    fail "release.yml: the image job, which runs on a pull request, holds package scope, logs in or pushes"
for name in image-push image-manifest; do
    cases=$((cases + 1))
    job "$name" | grep -Eq "^    if: \\$\\{\\{ github.event_name != 'pull_request'( && [^|]*)? \\}\\}$" ||
        fail "release.yml: the $name job runs on a pull request"
done
cases=$((cases + 1))
job image-push | grep -Eq 'docker login' && job image-push | grep -Fq 'push=true' ||
    fail "release.yml: the image-push job pushes nothing"
cases=$((cases + 1))
[ "$(grep -c 'packages: write' "$workflow")" -eq 2 ] && job image-push | grep -Fq 'packages: write' &&
    job image-manifest | grep -Fq 'packages: write' ||
    fail "release.yml: packages: write is not on the image-push and image-manifest jobs alone"
for pair in "image gate" "image-push gate" "image-push image" "image-manifest gate" "image-manifest image-push" \
    "publish image-manifest" "sign gate" "sign build" "sign sbom" "sign image-manifest" "publish sign"; do
    name=${pair% *}
    need=${pair#* }
    cases=$((cases + 1))
    job "$name" | grep -Eq "^    needs: \\[(.*, )?$need(, .*)?\\]$" || fail "release.yml: the $name job does not wait for $need"
done
# image-push pushes the image the image job checked: it reads the ID the image job recorded and
# refuses a rebuild with another before it logs in.
cases=$((cases + 1))
job image | grep -Fq 'name: image-checked-${{ matrix.target }}' && job image-push | grep -Fq 'name: image-checked-${{ matrix.target }}' &&
    job image-push | grep -Fq 'if [ "$rebuilt" != "$checked" ]; then' ||
    fail "release.yml: image-push does not compare its rebuild with the image the image job checked"
cases=$((cases + 1))
sed -n '/^  pull_request:$/,/^[a-z]/p' "$workflow" | grep -Fqx '      - Containerfile' ||
    fail "release.yml: a pull request that changes the Containerfile does not run the image jobs"

# A step's run block, by the job and the start of the step's name.
step_script() {
    job "$1" | awk -v want="name: $2" '
        (index($0, "      - " want) == 1 || index($0, "        " want) == 1) { found = 1; next }
        found && /^        run: \|$/ { body = 1; next }
        body && /^          / { print substr($0, 11); next }
        body && /^$/ { print ""; next }
        body { exit }
    ' >"$3"
    [ -s "$3" ] || fail "release.yml: the $1 job has no step '$2' with a run block"
}

# --- a tag whose commit has no Containerfile -------------------------------------------------
# adversary_backfill_without_containerfile: a backfilled tag cut before the image existed builds
# no image and publishes the rest without IMAGES; a tag with one carries IMAGES.

for name in image image-push image-manifest; do
    cases=$((cases + 1))
    job "$name" | grep -Eq "^    if: .*needs\\.provenance\\.outputs\\.containerfile == 'true'" ||
        fail "release.yml: the $name job runs for a commit without a Containerfile"
done
publish_if=$(job publish | sed -n 's/^    if: //p')
cases=$((cases + 1))
case $publish_if in
    *"needs.image-manifest.result == 'success' || (needs.provenance.outputs.containerfile == 'false' && needs.image-manifest.result == 'skipped')"*) ;;
    *) fail "release.yml: publish does not run once image-manifest is skipped for a commit without a Containerfile: $publish_if" ;;
esac
cases=$((cases + 1))
[ "$(printf '%s' "$publish_if" | grep -o "result == 'skipped'" | grep -c '' || true)" -eq 1 ] ||
    fail "release.yml: publish runs on another skipped job: $publish_if"
cases=$((cases + 1))
job publish | grep -Eq "^    if: .*needs\\.gate\\.result == 'success' && needs\\.build\\.result == 'success' && needs\\.sbom\\.result == 'success'" ||
    fail "release.yml: publish does not need a green gate, build and sbom: $publish_if"
# sign, which publish waits for, runs on the same answers: a commit without a Containerfile is
# signed without IMAGES, and nothing is signed past a failed gate, build or sbom.
sign_if=$(job sign | sed -n 's/^    if: //p')
cases=$((cases + 1))
case $sign_if in
    *"needs.gate.result == 'success' && needs.build.result == 'success' && needs.sbom.result == 'success' && (needs.image-manifest.result == 'success' || (needs.provenance.outputs.containerfile == 'false' && needs.image-manifest.result == 'skipped'))"*) ;;
    *) fail "release.yml: sign does not run on a green gate, build and sbom, with IMAGES or for a commit without a Containerfile: $sign_if" ;;
esac
cases=$((cases + 1))
case $publish_if in
    *"needs.sign.result == 'success'"*) ;;
    *) fail "release.yml: publish runs without a signed release: $publish_if" ;;
esac

mkdir -p "$work/steps"
step_script provenance "Whether the commit builds an image" "$work/steps/containerfile.sh"
# provenance's answer for a commit of <version>, with or without a root Containerfile: true,
# false, or the step fails naming the file (the answer is then "fails").
provenance_answer() {
    rm -rf "$work/commit"
    mkdir -p "$work/commit"
    [ "$2" = without ] || cp "$containerfile" "$work/commit/Containerfile"
    : >"$work/commit/output"
    if (cd "$work/commit" && GITHUB_OUTPUT=$work/commit/output GITHUB_STEP_SUMMARY=$work/commit/summary VERSION=$1 \
        bash "$work/steps/containerfile.sh" >/dev/null 2>"$work/commit/err"); then
        sed -n 's/^containerfile=//p' "$work/commit/output"
    elif [ ! -s "$work/commit/output" ] && grep -q 'no Containerfile at the repository root' "$work/commit/err"; then
        echo fails
    else
        echo "broken: $(cat "$work/commit/output" "$work/commit/err")"
    fi
}
for row in "0.26.0 with true" "0.25.3 with true" "0.25.3 without false" "0.9.0 without false" \
    "0.26.0 without fails" "0.26.1 without fails" "0.100.0 without fails" "1.0.0 without fails"; do
    set -- $row
    cases=$((cases + 1))
    answer=$(provenance_answer "$1" "$2")
    [ "$answer" = "$3" ] ||
        fail "release.yml: provenance answers '$answer' for $1 $2 a Containerfile, not '$3'"
done
for version in "" "0.26" "v0.26.0"; do
    cases=$((cases + 1))
    answer=$(provenance_answer "$version" without)
    case $answer in
        broken:*) [ ! -s "$work/commit/output" ] || fail "release.yml: provenance answers for the version '$version': $answer" ;;
        *) fail "release.yml: provenance answers '$answer' for the version '$version'" ;;
    esac
done

# sign's checksum step (publish's before story:release-artifacts-signed) on the downloaded
# artifacts, with and without IMAGES.
step_script sign "Check each artifact against the hash its job wrote" "$work/steps/sums.sh"
sums() {
    expected=$1
    with=$2
    rm -rf "$work/dist"
    mkdir -p "$work/dist"
    for file in b10x-spindle-0.26.0-x86_64-unknown-linux-gnu.tar.gz b10x-spindle-0.26.0-aarch64-unknown-linux-gnu.tar.gz \
        b10x-spindle-0.26.0-x86_64-unknown-linux-musl.tar.gz b10x-spindle-0.26.0-aarch64-apple-darwin.tar.gz \
        b10x-spindle-0.26.0-x86_64-apple-darwin.tar.gz b10x-spindle-0.26.0.cdx.json $with; do
        case $file in
            IMAGES) printf 'ghcr.io/beyond10x/spindle:0.26.0@sha256:%s\n' "$hex" >"$work/dist/$file" ;;
            *) printf '%s\n' "$file" >"$work/dist/$file" ;;
        esac
        (cd "$work/dist" && sha256sum "$file" >"$file.sha256")
    done
    (cd "$work/dist" && VERSION=0.26.0 IMAGES_EXPECTED=$expected bash "$work/steps/sums.sh" >"$work/sums.out" 2>&1)
}
cases=$((cases + 1))
sums false "" && [ "$(grep -c '' "$work/dist/SHA256SUMS")" -eq 6 ] && ! grep -q IMAGES "$work/dist/SHA256SUMS" ||
    fail "release.yml: publish does not sum the six assets of a commit without a Containerfile: $(cat "$work/sums.out")"
cases=$((cases + 1))
sums true IMAGES && [ "$(grep -c '' "$work/dist/SHA256SUMS")" -eq 7 ] && grep -q ' IMAGES$' "$work/dist/SHA256SUMS" ||
    fail "release.yml: publish does not list IMAGES in SHA256SUMS: $(cat "$work/sums.out")"
cases=$((cases + 1))
! sums true "" || fail "release.yml: publish passes a release with an image but no IMAGES"
cases=$((cases + 1))
! sums false IMAGES || fail "release.yml: publish passes an IMAGES nobody expected"
cases=$((cases + 1))
! sums "" IMAGES || fail "release.yml: publish passes when it does not know whether the commit has an image"

# cosign: sign-blob writes the cksum of the blob as its bundle (and fails on the asset named in
# cosign-fail-on), verify-blob passes only a blob whose sha256 is the bundle's; sign and verify of
# an image print it. Every call is appended to cosign-log.
mkdir -p "$work/sigtools"
printf '#!%s\nrec=%s\n' "$shell" "$work/rec" >"$work/sigtools/cosign"
cat >>"$work/sigtools/cosign" <<'STUB'
printf '%s\n' "$*" >>"$rec/cosign-log"
command=$1
shift
bundle=""
subject=""
while [ $# -gt 0 ]; do
    case $1 in
        --bundle | --certificate-identity | --certificate-oidc-issuer) [ $# -ge 2 ] || exit 2; [ "$1" != --bundle ] || bundle=$2; shift 2 ;;
        --*) shift ;;
        *) subject=$1; shift ;;
    esac
done
case $command in
    sign-blob)
        [ -n "$bundle" ] && [ -f "$subject" ] || exit 2
        if [ -f "$rec/cosign-fail-on" ] && [ "$(basename "$subject")" = "$(cat "$rec/cosign-fail-on")" ]; then
            echo "stub cosign: no signature for $subject" >&2
            exit 1
        fi
        cksum <"$subject" >"$bundle"
        ;;
    verify-blob)
        [ -f "$bundle" ] && [ -f "$subject" ] || exit 1
        [ "$(cksum <"$subject")" = "$(cat "$bundle")" ] || { echo "stub cosign: invalid signature" >&2; exit 1; }
        echo "Verified OK"
        ;;
    sign | verify) [ -n "$subject" ] || exit 2; echo "$command $subject" ;;
    version) echo "stub cosign" ;;
    *) exit 2 ;;
esac
STUB
chmod 755 "$work/sigtools/cosign"

# sign's signing step over the checked artifacts of sums, with IMAGES where expected.
step_script sign "Sign each asset" "$work/steps/sign.sh"
signed() {
    sums "$1" "$([ "$1" = false ] || echo IMAGES)" >/dev/null 2>&1 || return 1
    rm -rf "$work/signrun"
    mkdir -p "$work/signrun"
    rm -f "$work/rec/cosign-log"
    (cd "$work/dist" && PATH="$work/sigtools:$PATH" RUNNER_TEMP=$work/signrun \
        GITHUB_STEP_SUMMARY=$work/signrun/summary bash "$work/steps/sign.sh" >"$work/sign.out" 2>&1)
}
# The assets of a release of 0.26.0, with IMAGES where $1 is true, one per line.
assets_of() {
    for target in x86_64-unknown-linux-gnu aarch64-unknown-linux-gnu x86_64-unknown-linux-musl \
        aarch64-apple-darwin x86_64-apple-darwin; do
        echo "b10x-spindle-0.26.0-$target.tar.gz"
    done
    echo b10x-spindle-0.26.0.cdx.json
    [ "$1" = false ] || echo IMAGES
    echo SHA256SUMS
}

# adversary_publish_uploads_a_bundle_per_asset: publish's upload step with a gh stub uploads each
# asset and its bundle, IMAGES and its bundle only where expected, and refuses an asset or a
# bundle already on the page. gh: `release view` answers the names in page-names, `release
# upload` is appended to gh-upload, `release download` copies page/ into --dir, and `attestation
# verify` passes a subject whose cksum (an oci:// one by its digest) is in attested, naming the commit in attested-commit.
step_script publish "Upload the archives" "$work/steps/upload.sh"
mkdir -p "$work/ghtools"
printf '#!%s\nrec=%s\n' "$shell" "$work/rec" >"$work/ghtools/gh"
cat >>"$work/ghtools/gh" <<'STUB'
printf '%s\n' "$*" >>"$rec/gh-log"
case "$1 $2" in
    "release upload") printf '%s\n' "$*" >>"$rec/gh-upload" ;;
    "release view") cat "$rec/page-names" 2>/dev/null || true ;;
    "release download")
        dir=""
        while [ $# -gt 0 ]; do
            case $1 in --dir) dir=$2; shift 2 ;; *) shift ;; esac
        done
        [ -n "$dir" ] || exit 2
        mkdir -p "$dir"
        cp "$rec/page/"* "$dir/"
        ;;
    "attestation verify")
        case $3 in
            oci://*) sum=${3##*@sha256:} ;;
            *) [ -f "$3" ] || exit 1; sum=$(cksum <"$3") ;;
        esac
        grep -Fqx "$sum" "$rec/attested" || { echo "stub gh: no attestation for $3" >&2; exit 1; }
        # One attestation per line of attested-commit, `<commit> [<ref>]`: it names that commit
        # and is signed by release.yml at that ref, by default the run's own (refs/heads/main on a
        # workflow_dispatch, refs/tags/$TAG otherwise).
        own=refs/tags/$TAG
        [ "${GITHUB_EVENT_NAME:-}" != workflow_dispatch ] || own=refs/heads/main
        separator=""
        printf '['
        while read -r named ref; do
            printf '%s{"verificationResult":{"signature":{"certificate":{"buildSignerURI":"https://github.com/beyond10x/spindle/.github/workflows/release.yml@%s","sourceRepositoryDigest":"%s"}}}}' \
                "$separator" "${ref:-$own}" "$named"
            separator=","
        done <"$rec/attested-commit"
        printf ']\n'
        ;;
esac
exit 0
STUB
chmod 755 "$work/ghtools/gh"
upload() {
    rm -f "$work/rec/gh-upload"
    (cd "$work/dist" && PATH="$work/ghtools:$PATH" TAG=0.26.0 IMAGES_EXPECTED=$1 \
        GITHUB_STEP_SUMMARY=$work/upload.summary bash "$work/steps/upload.sh" >"$work/upload.out" 2>&1)
}
for expected in true false; do
    rm -f "$work/rec/page-names"
    cases=$((cases + 1))
    signed "$expected" || fail "adversary_publish_uploads_a_bundle_per_asset: sign fails with IMAGES_EXPECTED=$expected: $(cat "$work/sign.out" "$work/sums.out")"
    cases=$((cases + 1))
    upload "$expected" ||
        fail "adversary_publish_uploads_a_bundle_per_asset: publish's upload step fails with IMAGES_EXPECTED=$expected: $(cat "$work/upload.out")"
    uploaded=$(cat "$work/rec/gh-upload" 2>/dev/null || true)
    want=$(assets_of "$expected" | sed 'p; s/$/.sigstore.json/' | sort)
    cases=$((cases + 1))
    case $uploaded in
        "release upload 0.26.0 "*) [ "$(printf '%s\n' ${uploaded#release upload 0.26.0 } | sort)" = "$want" ] ;;
        *) false ;;
    esac || fail "adversary_publish_uploads_a_bundle_per_asset: publish uploads '$uploaded' with IMAGES_EXPECTED=$expected, not the $(printf '%s\n' "$want" | grep -c '') files: $(echo $want)"
    for present in SHA256SUMS b10x-spindle-0.26.0.cdx.json.sigstore.json; do
        printf 'b10x-spindle-0.26.0-x86_64-apple-darwin.tar.gz.extra\n%s\n' "$present" >"$work/rec/page-names"
        cases=$((cases + 1))
        ! upload "$expected" && [ ! -e "$work/rec/gh-upload" ] ||
            fail "adversary_publish_uploads_a_bundle_per_asset: publish uploads over $present already on the page"
    done
    rm -f "$work/rec/page-names"
done
# An asset whose bundle is missing is not uploaded, and nor is anything else.
signed true >/dev/null 2>&1 || true
rm -f "$work/dist/IMAGES.sigstore.json"
cases=$((cases + 1))
! upload true && [ ! -e "$work/rec/gh-upload" ] ||
    fail "adversary_publish_uploads_a_bundle_per_asset: publish uploads a release whose IMAGES has no bundle"
signed true >/dev/null 2>&1 || true
printf 'x\n' >"$work/dist/b10x-spindle-0.26.0.cdx.json"
cases=$((cases + 1))
! upload true && [ ! -e "$work/rec/gh-upload" ] ||
    fail "adversary_publish_uploads_a_bundle_per_asset: publish uploads an SBOM that is not the one SHA256SUMS lists"

# adversary_sign_signs_each_asset: sign's signing step writes one <asset>.sigstore.json per asset
# and calls cosign sign-blob once per asset; a cosign that fails on one asset fails the step.
for expected in true false; do
    cases=$((cases + 1))
    if ! signed "$expected"; then
        fail "adversary_sign_signs_each_asset: the step fails with IMAGES_EXPECTED=$expected: $(cat "$work/sign.out")"
        continue
    fi
    want=$(assets_of "$expected" | sort)
    cases=$((cases + 1))
    [ "$(cd "$work/dist" && ls -- *.sigstore.json | sed 's/\.sigstore\.json$//' | sort)" = "$want" ] ||
        fail "adversary_sign_signs_each_asset: the bundles with IMAGES_EXPECTED=$expected are not one per asset: $(cd "$work/dist" && ls)"
    cases=$((cases + 1))
    [ "$(sed -n 's/^sign-blob .* //p' "$work/rec/cosign-log" | sort)" = "$want" ] &&
        [ "$(grep -c '^sign-blob ' "$work/rec/cosign-log")" -eq "$(printf '%s\n' "$want" | grep -c '')" ] ||
        fail "adversary_sign_signs_each_asset: cosign sign-blob is not called once per asset with IMAGES_EXPECTED=$expected: $(cat "$work/rec/cosign-log")"
    cases=$((cases + 1))
    grep -Fqx 'sign-blob --yes --bundle SHA256SUMS.sigstore.json SHA256SUMS' "$work/rec/cosign-log" ||
        fail "adversary_sign_signs_each_asset: SHA256SUMS is not signed into SHA256SUMS.sigstore.json: $(cat "$work/rec/cosign-log")"
done
for broken in b10x-spindle-0.26.0.cdx.json IMAGES SHA256SUMS; do
    printf '%s\n' "$broken" >"$work/rec/cosign-fail-on"
    cases=$((cases + 1))
    ! signed true || fail "adversary_sign_signs_each_asset: the step passes though cosign fails on $broken"
done
rm -f "$work/rec/cosign-fail-on"

# --- a tag already in ghcr.io ----------------------------------------------------------------
# adversary_existing_tag_is_done_or_refused: image-manifest leaves a tag that lists exactly the
# two checked images as it is and writes IMAGES for it, refuses one that lists other images, and
# tags a version ghcr.io does not hold. The docker stub answers --raw with the list it holds and
# resolves a pinned reference only to the list whose bytes hash to its digest.

step_script image-manifest "Tag the manifest list" "$work/steps/tag.sh"
mkdir -p "$work/mytools"
printf '#!%s\ndir=%s\n' "$shell" "$work/mytag" >"$work/mytools/docker"
cat >>"$work/mytools/docker" <<'STUB'
printf '%s\n' "$*" >>"$dir/docker-log"
case "$*" in
    "buildx imagetools create"*) cp "$dir/created" "$dir/held"; exit 0 ;;
    "buildx imagetools inspect --raw "*)
        [ -f "$dir/held" ] || exit 1
        case $5 in
            *@sha256:*) [ "${5##*@sha256:}" = "$(sha256sum <"$dir/held" | cut -d ' ' -f 1)" ] || exit 1 ;;
        esac
        cat "$dir/held"
        ;;
    "buildx imagetools inspect "*)
        [ -f "$dir/held" ] || { echo "ERROR: $4: not found" >&2; exit 1; }
        echo "Name: $4"
        ;;
    *) exit 1 ;;
esac
STUB
chmod 755 "$work/mytools/docker"
list() {
    printf '{"schemaVersion":2,"mediaType":"application/vnd.oci.image.index.v1+json","manifests":[{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:%064d","size":1,"platform":{"architecture":"amd64","os":"linux"}},{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:%064d","size":1,"platform":{"architecture":"arm64","os":"linux"}}]}' "$1" "$2"
}
mytag() {
    rm -rf "$work/mytag"
    mkdir -p "$work/mytag/digests" "$work/mytag/scripts"
    ln -s "$subject" "$work/mytag/scripts/release-linux-binary.sh"
    printf 'sha256:%064d\n' 1 >"$work/mytag/digests/x86_64-unknown-linux-gnu"
    printf 'sha256:%064d\n' 2 >"$work/mytag/digests/aarch64-unknown-linux-gnu"
    list 1 2 >"$work/mytag/created"
    [ -z "$1" ] || list $1 >"$work/mytag/held"
    : >"$work/mytag/docker-log"
    (cd "$work/mytag" && PATH="$work/mytools:$PATH" IMAGE=ghcr.io/beyond10x/spindle VERSION=0.26.0 \
        GITHUB_STEP_SUMMARY="$work/mytag/summary" GITHUB_REPOSITORY=beyond10x/spindle \
        bash "$work/steps/tag.sh" >"$work/mytag/out" 2>&1)
}
held_digest() {
    list 1 2 | sha256sum | cut -d ' ' -f 1
}

cases=$((cases + 1))
mytag "" || fail "adversary_existing_tag_is_done_or_refused: a new version is not tagged: $(cat "$work/mytag/out")"
cases=$((cases + 1))
[ "$(grep -c 'imagetools create --tag ghcr.io/beyond10x/spindle:0.26.0 ' "$work/mytag/docker-log")" -eq 1 ] ||
    fail "adversary_existing_tag_is_done_or_refused: a new version is not tagged once: $(cat "$work/mytag/docker-log")"
cases=$((cases + 1))
[ "$(cat "$work/mytag/images/IMAGES" 2>/dev/null)" = "ghcr.io/beyond10x/spindle:0.26.0@sha256:$(held_digest)" ] &&
    [ -s "$work/mytag/images/IMAGES.sha256" ] ||
    fail "adversary_existing_tag_is_done_or_refused: IMAGES of a new tag is not the list's digest: $(cat "$work/mytag/images/IMAGES" 2>/dev/null)"

cases=$((cases + 1))
mytag "1 2" || fail "adversary_existing_tag_is_done_or_refused: a tag that lists the two checked images fails: $(cat "$work/mytag/out")"
cases=$((cases + 1))
! grep -q 'imagetools create' "$work/mytag/docker-log" ||
    fail "adversary_existing_tag_is_done_or_refused: a tag that lists the two checked images is tagged again"
cases=$((cases + 1))
[ "$(cat "$work/mytag/images/IMAGES" 2>/dev/null)" = "ghcr.io/beyond10x/spindle:0.26.0@sha256:$(held_digest)" ] ||
    fail "adversary_existing_tag_is_done_or_refused: IMAGES of a tag already done is not its list's digest: $(cat "$work/mytag/images/IMAGES" 2>/dev/null)"

for held in "3 4" "1 3" "2 1"; do
    cases=$((cases + 1))
    ! mytag "$held" || fail "adversary_existing_tag_is_done_or_refused: a tag that lists the images '$held' passes"
    cases=$((cases + 1))
    ! grep -q 'imagetools create' "$work/mytag/docker-log" && [ ! -e "$work/mytag/images/IMAGES" ] ||
        fail "adversary_existing_tag_is_done_or_refused: a tag that lists the images '$held' is moved or written to IMAGES"
done


# --- adversary_w31_U2 ------------------------------------------------------------------------
# Cases of wave 31's adversary on story:spindle-image-published.

# A setuid or setgid binary owned by root (COPY's default owner) runs as UID 0 under any USER: the
# kernel honours the bit, since docker run sets no no-new-privileges by default.
for mode in 4555 2555 6555 u+s; do
    recipe "FROM $base" "COPY --chmod=$mode b10x-spindle /b10x-spindle" 'USER 65532:65532' 'ENTRYPOINT ["/b10x-spindle"]'
    expect refuse "adversary_w31_U2: COPY --chmod=$mode makes the entrypoint setuid or setgid root" \
        containerfile "$work/Containerfile"
done

# Docker reads an escape followed by spaces or tabs as a line continuation
# (lineContinuationRegex `\\[ \t]*$` in BuildKit's Dockerfile parser), so the check's "no
# continuation line" holds only where the backslash is the line's last byte.
for trailing in ' ' '	'; do
    good_recipe
    printf 'LABEL a=b \\%s\n' "$trailing" >>"$work/Containerfile"
    expect refuse "adversary_w31_U2: a continuation line whose backslash is followed by whitespace" \
        containerfile "$work/Containerfile"
done

# FROM with a flag before a pinned image: refused only by the check for a space in FROM's
# argument, which no other case reaches (a stage name also breaks the digest's length).
recipe "FROM --platform=linux/amd64 $base" 'COPY b10x-spindle /b10x-spindle' 'USER 65532' 'ENTRYPOINT ["/b10x-spindle"]'
expect refuse "adversary_w31_U2: FROM with --platform before a pinned image" containerfile "$work/Containerfile"

# A user with two colons: refused only by numeric_user's `*:*:*`, which no other case reaches.
for user in 65532:65532:65532 65532:65532:0; do
    recipe "FROM $base" 'COPY b10x-spindle /b10x-spindle' "USER $user" 'ENTRYPOINT ["/b10x-spindle"]'
    expect refuse "adversary_w31_U2: USER '$user'" containerfile "$work/Containerfile"
    printf '%s\n' "$user" >"$work/rec/user-out"
    expect refuse "adversary_w31_U2: the image runs as '$user'" image-user "$checked"
done

# A third entry whose digest is not sha256 is not counted, so a list of three entries passes as two.
printf '%s\n' '{"schemaVersion":2,"mediaType":"application/vnd.oci.image.index.v1+json","manifests":[{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000001","size":1,"platform":{"os":"linux","architecture":"amd64"}},{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000002","size":1,"platform":{"os":"linux","architecture":"arm64"}},{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha512:00000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000000003","size":1}]}' >"$work/rec/raw"
echo 0 >"$work/rec/raw-status"
expect refuse "adversary_w31_U2: a third entry with a sha512 digest and no platform" manifest-list "$listed"

# images-line with an empty version: the line `<repository>:@sha256:<digest>` names no tag.
printf '%s:@sha256:%s\n' "$repository" "$hex" >"$work/IMAGES"
expect refuse "adversary_w31_U2: IMAGES with an empty version" images-line "$work/IMAGES" "$repository" ""

# The image job's `if` starts with !cancelled(), so no implicit success() guards it: the gate's
# success is its only guard against pushing a commit the gate did not pass, and a skipped gate is
# accepted only on a pull request.
image_if=$(job image | sed -n 's/^    if: //p')
cases=$((cases + 1))
case $image_if in
    *"needs.gate.result == 'success'"*) ;;
    *) fail "adversary_w31_U2: the image job runs without a green gate: $image_if" ;;
esac
cases=$((cases + 1))
skipped=$(printf '%s' "$image_if" | grep -o "needs.gate.result == 'skipped'" | grep -c '' || true)
paired=$(printf '%s' "$image_if" | grep -o "github.event_name == 'pull_request' && needs.gate.result == 'skipped'" | grep -c '' || true)
[ "$skipped" -eq "$paired" ] ||
    fail "adversary_w31_U2: the image job accepts a skipped gate outside a pull request: $image_if"

# The step of image-manifest that refuses a tag already in ghcr.io, run under bash with a docker
# stub: the tag exists, the tag is not found, and the registry cannot be asked.
tag_step=$work/tag-step.sh
job image-manifest | awk '
    /^      - name: Tag the manifest list/ { found = 1; next }
    found && /^        run: \|$/ { body = 1; next }
    body && /^          / { print substr($0, 11); next }
    body { exit }
' >"$tag_step"
mkdir -p "$work/tagtools"
printf '#!%s\ndir=%s\n' "$shell" "$work/tagstep" >"$work/tagtools/docker"
cat >>"$work/tagtools/docker" <<'STUB'
printf '%s\n' "$*" >>"$dir/docker-log"
case "$*" in
    "buildx imagetools create"*) exit 1 ;;
    "buildx imagetools inspect "*" "*) exit 1 ;;
    "buildx imagetools inspect "*)
        case $(cat "$dir/inspect-mode") in
            exists) echo "Name: $4"; exit 0 ;;
            missing) echo "ERROR: $4: not found" >&2; exit 1 ;;
            unreachable) echo "ERROR: failed to do request: Head \"https://ghcr.io/v2/manifests\": dial tcp: i/o timeout" >&2; exit 1 ;;
        esac
        ;;
esac
exit 1
STUB
chmod 755 "$work/tagtools/docker"
tag_run() {
    rm -rf "$work/tagstep"
    mkdir -p "$work/tagstep/digests"
    printf 'sha256:%064d\n' 1 >"$work/tagstep/digests/x86_64-unknown-linux-gnu"
    printf 'sha256:%064d\n' 2 >"$work/tagstep/digests/aarch64-unknown-linux-gnu"
    printf '%s\n' "$1" >"$work/tagstep/inspect-mode"
    : >"$work/tagstep/docker-log"
    (cd "$work/tagstep" && PATH="$work/tagtools:$PATH" IMAGE=ghcr.io/beyond10x/spindle VERSION=0.26.0 \
        GITHUB_STEP_SUMMARY="$work/tagstep/summary" GITHUB_REPOSITORY=beyond10x/spindle \
        bash "$tag_step" >"$work/tagstep/out" 2>"$work/tagstep/err") || true
}
cases=$((cases + 1))
if [ ! -s "$tag_step" ]; then
    fail "adversary_w31_U2: image-manifest has no step 'Tag the manifest list' with a run block"
else
    tag_run exists
    grep -Fqx "buildx imagetools inspect ghcr.io/beyond10x/spindle:0.26.0" "$work/tagstep/docker-log" &&
        ! grep -q 'imagetools create' "$work/tagstep/docker-log" ||
        fail "adversary_w31_U2: image-manifest tags a version already in ghcr.io: $(tr '\n' ';' <"$work/tagstep/docker-log")"
    cases=$((cases + 1))
    tag_run missing
    grep -q 'imagetools create --tag ghcr.io/beyond10x/spindle:0.26.0 ' "$work/tagstep/docker-log" ||
        fail "adversary_w31_U2: image-manifest does not tag a version ghcr.io does not hold: $(tr '\n' ';' <"$work/tagstep/docker-log") $(cat "$work/tagstep/err")"
    cases=$((cases + 1))
    tag_run unreachable
    ! grep -q 'imagetools create' "$work/tagstep/docker-log" ||
        fail "adversary_w31_U2: image-manifest tags the version when ghcr.io cannot say whether it holds it (inspect failed with a timeout, not 'not found'): $(tr '\n' ';' <"$work/tagstep/docker-log")"
fi

# --- adversary_w31_U2, round 2 ---------------------------------------------------------------

# BuildKit drops a line's trailing "\r\n" before it looks for the escape (trimNewline), so a
# backslash before a carriage return is a continuation line too.
good_recipe
printf 'LABEL a=b \\\r\n' >>"$work/Containerfile"
expect refuse "adversary_w31_U2: a continuation line whose backslash is followed by a carriage return" \
    containerfile "$work/Containerfile"

# A tag pushed for a new release whose commit has no Containerfile at the root (moved or renamed)
# is no tag cut before the image existed: provenance must not answer containerfile=false for it,
# or the release publishes green without IMAGES and without an image.
r2=$work/r2
rm -rf "$r2"
mkdir -p "$r2/commit/deploy"
cp "$containerfile" "$r2/commit/deploy/Containerfile"
: >"$r2/commit/output"
cases=$((cases + 1))
if [ ! -s "$work/steps/containerfile.sh" ]; then
    fail "adversary_w31_U2: provenance has no step 'Whether the commit builds an image'"
else
    (cd "$r2/commit" && GITHUB_OUTPUT=$r2/commit/output GITHUB_STEP_SUMMARY=$r2/commit/summary \
        GITHUB_EVENT_NAME=push GITHUB_REF_TYPE=tag GITHUB_REF_NAME=0.26.0 EVENT=push TAG=0.26.0 VERSION=0.26.0 \
        bash "$work/steps/containerfile.sh" >/dev/null 2>&1) || true
    ! grep -Fqx 'containerfile=false' "$r2/commit/output" ||
        fail "adversary_w31_U2: a tag push of 0.26.0 whose Containerfile moved to deploy/ answers containerfile=false, so the release publishes without IMAGES"
fi

# image-push and image-manifest carry no status function in their `if`, so success() is implied
# and a failed or skipped gate, image or image-push keeps them from running.
for name in image-push image-manifest; do
    cases=$((cases + 1))
    if job "$name" | grep '^    if: ' | grep -Eq 'always\(\)|cancelled\(\)|failure\(\)'; then
        fail "adversary_w31_U2: the $name job's if holds a status function, so it runs past a failed need: $(job "$name" | grep '^    if: ')"
    fi
done

# image-manifest's tag step: an inspect error that only contains the words "not found" (here a
# credential helper missing from PATH) is no answer that the tag is absent.
mkdir -p "$r2/tools"
printf '#!%s\ndir=%s\n' "$shell" "$r2/tag" >"$r2/tools/docker"
cat >>"$r2/tools/docker" <<'STUB'
printf '%s\n' "$*" >>"$dir/docker-log"
case "$*" in
    "buildx imagetools create"*) exit 1 ;;
    "buildx imagetools inspect --raw "*) exit 1 ;;
    "buildx imagetools inspect "*)
        echo 'ERROR: error getting credentials - err: exec: "docker-credential-ghcr": executable file not found in $PATH, out: ``' >&2
        exit 1
        ;;
esac
exit 1
STUB
chmod 755 "$r2/tools/docker"
r2_tag() {
    tools=$1
    rm -rf "$r2/tag"
    mkdir -p "$r2/tag/digests" "$r2/tag/scripts"
    ln -s "$subject" "$r2/tag/scripts/release-linux-binary.sh"
    printf 'sha256:%064d\n' 1 >"$r2/tag/digests/x86_64-unknown-linux-gnu"
    printf 'sha256:%064d\n' 2 >"$r2/tag/digests/aarch64-unknown-linux-gnu"
    : >"$r2/tag/docker-log"
    (cd "$r2/tag" && PATH="$tools:$PATH" IMAGE=ghcr.io/beyond10x/spindle VERSION=0.26.0 \
        GITHUB_STEP_SUMMARY="$r2/tag/summary" GITHUB_REPOSITORY=beyond10x/spindle \
        bash "$work/steps/tag.sh" >"$r2/tag/out" 2>&1)
}
cases=$((cases + 1))
r2_tag "$r2/tools" || true
! grep -q 'imagetools create' "$r2/tag/docker-log" ||
    fail "adversary_w31_U2: image-manifest tags the version on an inspect error that only contains 'not found': $(tr '\n' ';' <"$r2/tag/docker-log")"

# An existing tag that lists the two checked images on their platforms and a third entry, with or
# without a platform, is not the list of the two checked images.
for third in '{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000003","size":1}' \
    '{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000003","size":1,"platform":{"architecture":"unknown","os":"unknown"}}' \
    '{"mediaType":"application/vnd.oci.image.manifest.v1+json","digest":"sha256:0000000000000000000000000000000000000000000000000000000000000001","size":1,"platform":{"architecture":"amd64","os":"linux"}}'; do
    # mytag's setup, with ghcr.io holding the two checked images and the third entry.
    rm -rf "$work/mytag"
    mkdir -p "$work/mytag/digests" "$work/mytag/scripts"
    ln -s "$subject" "$work/mytag/scripts/release-linux-binary.sh"
    printf 'sha256:%064d\n' 1 >"$work/mytag/digests/x86_64-unknown-linux-gnu"
    printf 'sha256:%064d\n' 2 >"$work/mytag/digests/aarch64-unknown-linux-gnu"
    list 1 2 >"$work/mytag/created"
    printf '%s]}' "$(list 1 2 | sed 's|]}$||'),$third" >"$work/mytag/held"
    : >"$work/mytag/docker-log"
    cases=$((cases + 1))
    [ "$(grep -o '"digest":' "$work/mytag/held" | grep -c '')" -eq 3 ] ||
        fail "adversary_w31_U2: the probe list holds no third entry: $(cat "$work/mytag/held")"
    cases=$((cases + 1))
    if (cd "$work/mytag" && PATH="$work/mytools:$PATH" IMAGE=ghcr.io/beyond10x/spindle VERSION=0.26.0 \
        GITHUB_STEP_SUMMARY="$work/mytag/summary" GITHUB_REPOSITORY=beyond10x/spindle \
        bash "$work/steps/tag.sh" >"$work/mytag/out" 2>&1); then
        fail "adversary_w31_U2: an existing tag that lists a third entry passes: $third"
    fi
    cases=$((cases + 1))
    ! grep -q 'imagetools create' "$work/mytag/docker-log" && [ ! -e "$work/mytag/images/IMAGES" ] ||
        fail "adversary_w31_U2: an existing tag with a third entry is moved or written to IMAGES"
done

# --- signed release assets -------------------------------------------------------------------
# story:release-artifacts-signed: each asset carries a cosign bundle and a provenance attestation,
# the image is signed by its digest, and only the signing jobs hold id-token: write.

# adversary_id_token_only_on_signing_jobs: in a copy of release.yml, id-token: write is on sign
# and image-manifest only, attestations: write on sign only, nothing is write-all, the top-level
# permissions are contents: read, the workflow runs on push, workflow_dispatch and pull_request
# only, and each job holding id-token: write has one job-level if of an accepted guard form, each
# false on a pull_request event:
#   ${{ github.event_name != 'pull_request' }}
#   ${{ github.event_name != 'pull_request' && <rest> }}
#   ${{ !cancelled() && github.event_name != 'pull_request' && <rest> }}
# where <rest> holds no || outside parentheses (a parenthesis inside a '...' or "..." literal
# counts as none), every literal is closed, and nothing follows the closing }}.
cat >"$work/permissions.awk" <<'AWK'
function trim(s) { sub(/^[ \t]+/, "", s); sub(/[ \t]+$/, "", s); return s }
function guarded(e,    q, a, b, c, rest, depth, i, ch, quote) {
    q = "'"
    a = "${{ github.event_name != " q "pull_request" q " }}"
    b = "${{ github.event_name != " q "pull_request" q " && "
    c = "${{ !cancelled() && github.event_name != " q "pull_request" q " && "
    if (e == a) return 1
    if (index(e, b) == 1) rest = substr(e, length(b) + 1)
    else if (index(e, c) == 1) rest = substr(e, length(c) + 1)
    else return 0
    if (length(rest) < 4 || substr(rest, length(rest) - 2) != " }}") return 0
    rest = substr(rest, 1, length(rest) - 3)
    if (index(rest, "{{") || index(rest, "}}") || trim(rest) == "") return 0
    depth = 0
    quote = ""
    # A literal's quote closes it; an escaped quote ('' inside '...') closes and reopens it.
    for (i = 1; i <= length(rest); i++) {
        ch = substr(rest, i, 1)
        if (quote != "") { if (ch == quote) quote = ""; continue }
        if (ch == q || ch == "\"") quote = ch
        else if (ch == "(") depth++
        else if (ch == ")") { depth--; if (depth < 0) return 0 }
        else if (ch == "|" && substr(rest, i + 1, 1) == "|" && depth == 0) return 0
    }
    return depth == 0 && quote == ""
}
# A character that makes a YAML key or value other than it reads: a quote (and with it an escape
# such as \x2d), a backslash, an anchor, an alias, a tag or a flow collection.
function spelled(s) {
    return index(s, "\"") || index(s, "'") || index(s, "\\") || index(s, "&") || index(s, "*") ||
        index(s, "!") || index(s, "{") || index(s, "[")
}
# A plain scalar goes on over the next, deeper indented lines: a job-level if followed by one is
# no longer the guard it reads as (text after its }} makes it an always-true format string).
pendingif != "" && /^[ \t]*$/ { next }
pendingif != "" && /^     / { print "if " pendingif " 0"; print "continued " pendingif }
pendingif != "" { pendingif = "" }
# Above run-block depth (keys of the workflow, its jobs and their steps), no key is quoted (a quoted
# scalar followed by a colon; a quoted list item such as a tag pattern is no key), merged
# or written as an explicit ? key, so every key is the word it reads as.
{
    match($0, /^ */)
    indent = RLENGTH
    body = substr($0, indent + 1)
    if (substr(body, 1, 2) == "- ") body = substr(body, 3)
}
indent <= 8 && body ~ /^["'].*["'][ \t]*:([ \t]|$)/ { print "quoted-key " NR }
indent <= 8 && body ~ /^<<[ \t]*:/ { print "merge-key " NR }
indent <= 8 && (body ~ /^[?:][ \t]/ || body == "?" || body == ":") { print "explicit-key " NR }
/^[ \t]*#/ { next }
/^[^ ]/ { top = $0; sub(/:.*/, "", top); job = ""; inperm = 0; blockat = -1 }
# Under jobs:, outside block scalars (run: |, path: |, ...), at any depth: each job is a line
# `  <name>:` whose keys sit at 4 spaces, nothing else is at 1 to 3 spaces, no key or list item
# starts with a quote, a backslash or a flow collection, every key is a plain word, and no value
# is a flow mapping or a flow sequence holding one, a quote or an escape. YAML reads any deeper
# indentation and any flow form alike, so the job and permission checks below hold only where
# the file has this shape.
function has(s, chars,    i) {
    for (i = 1; i <= length(chars); i++) if (index(s, substr(chars, i, 1))) return 1
    return 0
}
top == "jobs" && blockat >= 0 && (indent > blockat || body == "") { next }
top == "jobs" { blockat = -1 }
top == "jobs" && indent > 0 && body != "" {
    if (indent == 2) {
        if ($0 !~ /^  [a-z][a-z0-9_-]*:[ \t]*$/) print "job-shape " NR
        firstkey = 1
    } else {
        if (indent < 4 || (firstkey && indent != 4)) print "job-shape " NR
        firstkey = 0
    }
    item = substr($0, indent + 1)
    while (substr(item, 1, 2) == "- ") item = substr(item, 3)
    if (has(substr(item, 1, 1), "\"'{[\\")) print "spelled-key " NR
    colon = index(item, ":")
    if (colon > 0) {
        key = substr(item, 1, colon - 1)
        value = trim(substr(item, colon + 1))
        if (key !~ /^[A-Za-z0-9_-]+$/) print "spelled-key " NR
        if (substr(value, 1, 1) == "{" || (substr(value, 1, 1) == "[" && has(value, "{\"':\\"))) print "flow-mapping " NR
        if (value ~ /^[|>][-+0-9]*([ \t]+#.*)?$/) blockat = indent
    }
}
/^on:/ { inon = 1; next }
/^[^ ]/ { inon = 0 }
inon && /^  [^ ]/ { v = trim($0); sub(/:.*/, "", v); print "on " v }
top == "permissions" && spelled($0) { print "spelled-permission permissions" }
top == "permissions" && /^permissions:/ { v = trim(substr($0, 13)); if (v != "") print "top " v; next }
top == "permissions" && /^  [^ ]/ { print "top " trim($0) }
top == "jobs" && /^  [a-z][a-z0-9_-]*:[ ]*$/ { job = trim($0); sub(/:$/, "", job); inperm = 0; next }
job != "" && /^    [^ ]/ { inperm = 0 }
job != "" && /^    permissions:/ { inperm = (trim(substr($0, index($0, ":") + 1)) == "") }
job != "" && (inperm || /^    permissions:/) && spelled($0) { print "spelled-permission " job }
/write-all/ { print "write-all " (job != "" ? job : top) }
/id-token/ { print "id-token " (job != "" ? job : top) " " (inperm && /^      id-token: write$/ ? "block" : "other") }
/attestations["']?[ \t]*:/ { print "attestations " (job != "" ? job : top) " " (inperm && /^      attestations: write$/ ? "block" : "other") }
job != "" && /^    if:/ { e = trim(substr($0, index($0, ":") + 1)); print "if " job " " guarded(e); pendingif = job }
AWK
id_token_breach() {
    facts=$(awk -f "$work/permissions.awk" "$1")
    [ "$(printf '%s\n' "$facts" | sed -n 's/^top //p')" = "contents: read" ] ||
        { echo "the top-level permissions are not contents: read alone"; return 1; }
    [ "$(printf '%s\n' "$facts" | sed -n 's/^on //p' | sort | tr '\n' ' ')" = "pull_request push workflow_dispatch " ] ||
        { echo "the workflow runs on other events than push, workflow_dispatch and pull_request"; return 1; }
    ! printf '%s\n' "$facts" | grep -q '^write-all ' || { echo "a permission is write-all"; return 1; }
    odd=$(printf '%s\n' "$facts" | grep -E '^(spelled-permission|quoted-key|merge-key|explicit-key|continued|job-shape|spelled-key|flow-mapping) ' | tr '\n' ';')
    [ -z "$odd" ] ||
        { echo "a permission is spelled with a quote, escape, anchor, alias, tag or flow, a key is quoted, merged, explicit or not a plain word, a value is a flow mapping, a job is not '  <name>:' with its keys at 4 spaces, or a job's if goes on over another line: $odd"; return 1; }
    [ "$(printf '%s\n' "$facts" | grep '^id-token ' | sort | tr '\n' ';')" = "id-token image-manifest block;id-token sign block;" ] ||
        { echo "id-token is not write on sign and image-manifest alone: $(printf '%s\n' "$facts" | grep '^id-token ' | tr '\n' ';')"; return 1; }
    [ "$(printf '%s\n' "$facts" | grep '^attestations ' | tr '\n' ';')" = "attestations sign block;" ] ||
        { echo "attestations is not write on sign alone: $(printf '%s\n' "$facts" | grep '^attestations ' | tr '\n' ';')"; return 1; }
    for holder in sign image-manifest; do
        [ "$(printf '%s\n' "$facts" | grep "^if $holder " | tr '\n' ';')" = "if $holder 1;" ] ||
            { echo "the $holder job, which holds id-token: write, has no single if of an accepted guard form"; return 1; }
    done
}
cases=$((cases + 1))
why=$(id_token_breach "$workflow") || fail "adversary_id_token_only_on_signing_jobs: release.yml: $why"
# Each copy breaks one rule; the check must refuse every one.
mutant() {
    awk -v kind="$1" '
        /^  [a-z][a-z0-9_-]*:$/ { job = $1 }
        /^[^ ]/ { job = "" }
        kind == "if-removed" && job == "sign:" && /^    if:/ { next }
        kind == "or-true" && job == "sign:" && /^    if:/ { sub(/ }}$/, " || true }}") }
        kind == "or-true-outside" && job == "sign:" && /^    if:/ { $0 = $0 " || true" }
        kind == "unparenthesised-or" && job == "image-manifest:" && /^    if:/ { sub(/ }}$/, " || github.event_name == '"'"'pull_request'"'"' }}") }
        kind == "folded-if" && job == "sign:" && /^    if:/ { print "    if: >-"; sub(/^    if:/, "     "); }
        kind == "quoted-parens" && job == "sign:" && /^    if:/ { sub(/ }}$/, " \\&\\& '"'"'('"'"' || true || '"'"')'"'"' }}") }
        kind == "double-quoted-parens" && job == "image-manifest:" && /^    if:/ { sub(/ }}$/, " \\&\\& \"(\" || true || \")\" }}") }
        kind == "escaped-quote-parens" && job == "sign:" && /^    if:/ { sub(/ }}$/, " \\&\\& '"'"'a'"''"'('"'"' || true || '"'"')'"'"' }}") }
        kind == "unclosed-literal" && job == "sign:" && /^    if:/ { sub(/ }}$/, " \\&\\& '"'"'(x }}") }
        kind == "anchor-alias" && job == "sign:" && $0 == "    permissions:" { $0 = "    permissions: &granted" }
        kind == "continued-after-blank" && job == "image-manifest:" && /^    if:/ { print; print ""; print "      && true"; next }
        { print }
        kind == "top" && $0 == "permissions:" { print "  id-token: write" }
        kind == "build" && $0 == "  build:" { print "    permissions:"; print "      contents: read"; print "      id-token: write" }
        kind == "write-all" && $0 == "  ui:" { print "    permissions: write-all" }
        kind == "flow" && $0 == "  gate:" { print "    permissions: { contents: read, id-token: write }" }
        kind == "attest-publish" && $0 == "      contents: write" { print "      attestations: write" }
        kind == "target" && $0 == "  pull_request:" { print "  pull_request_target:" }
        kind == "anchor-alias" && $0 == "  ui:" { print "    permissions: *granted" }
        kind == "merge-key" && $0 == "  ui:" { print "    <<: *granted" }
        kind == "explicit-key" && $0 == "  ui:" { print "    ? permissions"; print "    : read-all" }
        kind == "step-quoted-key" && $0 == "      - name: Sign each asset with cosign" { print "        \"continue-on-error\": true" }
        kind == "flow-value" && $0 == "  publish:" { print "    env: {A: b}" }
        kind == "indent-three" && $0 == "  ui:" { print "   timeout-minutes: 5" }
    ' "$workflow" >"$work/mutant.yml"
}
for kind in top build if-removed or-true or-true-outside unparenthesised-or folded-if write-all flow attest-publish target \
    quoted-parens double-quoted-parens escaped-quote-parens unclosed-literal anchor-alias merge-key explicit-key \
    continued-after-blank step-quoted-key flow-value indent-three; do
    mutant "$kind"
    cases=$((cases + 1))
    if cmp -s "$workflow" "$work/mutant.yml"; then
        fail "adversary_id_token_only_on_signing_jobs: the copy '$kind' is release.yml unchanged"
    elif id_token_breach "$work/mutant.yml" >/dev/null; then
        fail "adversary_id_token_only_on_signing_jobs: a copy of release.yml with '$kind' passes"
    fi
done

# adversary_image_signed_by_manifest_digest: image-manifest's signing step signs
# <image>@sha256:<digest> read from IMAGES, never a tag, and signs nothing for an IMAGES line that
# is not the release's image pinned by digest.
step_script image-manifest "Sign the manifest list" "$work/steps/sign-image.sh"
image_signs() {
    rm -rf "$work/signimage"
    mkdir -p "$work/signimage/images"
    printf '%s\n' "$2" >"$work/signimage/images/IMAGES"
    rm -f "$work/rec/cosign-log"
    (cd "$work/signimage" && PATH="$work/sigtools:$PATH" IMAGE=ghcr.io/beyond10x/spindle VERSION=0.26.0 \
        GITHUB_STEP_SUMMARY=$work/signimage/summary bash "$1" >"$work/signimage/out" 2>&1)
}
# Passes when the step signs exactly the image by the digest of a good IMAGES line and nothing
# for a bad one.
image_signed_by_digest() {
    image_signs "$1" "ghcr.io/beyond10x/spindle:0.26.0@sha256:$hex" || { echo "the step fails: $(cat "$work/signimage/out")"; return 1; }
    [ "$(cat "$work/rec/cosign-log" 2>/dev/null)" = "sign --yes ghcr.io/beyond10x/spindle@sha256:$hex" ] ||
        { echo "cosign was called as '$(tr '\n' ';' <"$work/rec/cosign-log" 2>/dev/null)', not sign --yes ghcr.io/beyond10x/spindle@sha256:$hex"; return 1; }
    for line in "ghcr.io/beyond10x/spindle:0.26.0" "ghcr.io/beyond10x/spindle:0.25.0@sha256:$hex" \
        "ghcr.io/beyond10x/other:0.26.0@sha256:$hex" "ghcr.io/beyond10x/spindle:0.26.0@sha256:${hex%?}" ""; do
        if image_signs "$1" "$line" || [ -s "$work/rec/cosign-log" ]; then
            echo "the step signs for the IMAGES line '$line': $(tr '\n' ';' <"$work/rec/cosign-log" 2>/dev/null)"
            return 1
        fi
    done
}
cases=$((cases + 1))
why=$(image_signed_by_digest "$work/steps/sign-image.sh") || fail "adversary_image_signed_by_manifest_digest: $why"
sed 's|^cosign sign --yes .*|cosign sign --yes "${IMAGE}:${VERSION}"|' "$work/steps/sign-image.sh" >"$work/steps/sign-image-tag.sh"
cases=$((cases + 1))
if cmp -s "$work/steps/sign-image.sh" "$work/steps/sign-image-tag.sh"; then
    fail "adversary_image_signed_by_manifest_digest: the step has no line 'cosign sign --yes ...' to turn into a tag"
elif image_signed_by_digest "$work/steps/sign-image-tag.sh" >/dev/null; then
    fail "adversary_image_signed_by_manifest_digest: a step that signs <image>:<version> passes"
fi

# adversary_pinned_tools_are_checked: sign, image-manifest and publish each fetch cosign v3.1.6 in
# one identical step that checks it with sha256sum --check --strict against the pinned sha256
# before it runs it, so a download with one byte changed stops the step before cosign runs; no
# other step fetches cosign; every uses: in release.yml, actions/attest-build-provenance among
# them, names a 40-hex commit.
cosign_sha256=318a99ade4156a0c4113aa983b46c0a0830fa7896a096c63121ee47b610a94c6
attest_commit=4d101475d8b20a2381f78447822ac1eab6504dd8
# A step's whole text, from its `- name:` line to the next step or job.
step_text() {
    job "$1" | awk -v want="      - name: $2" '
        index($0, want) == 1 { found = 1; print; next }
        found && (/^      - / || /^      #/ || /^  [a-z]/) { exit }
        found { print }
    '
}
for name in sign image-manifest publish; do
    step_text "$name" "Install cosign" >"$work/steps/cosign-$name.yml"
done
cases=$((cases + 1))
[ -s "$work/steps/cosign-sign.yml" ] && cmp -s "$work/steps/cosign-sign.yml" "$work/steps/cosign-image-manifest.yml" &&
    cmp -s "$work/steps/cosign-sign.yml" "$work/steps/cosign-publish.yml" ||
    fail "adversary_pinned_tools_are_checked: sign, image-manifest and publish do not each hold the same step 'Install cosign'"
cases=$((cases + 1))
grep -Fqx "          COSIGN_VERSION: '3.1.6'" "$work/steps/cosign-sign.yml" &&
    grep -Fqx "          COSIGN_SHA256: $cosign_sha256" "$work/steps/cosign-sign.yml" ||
    fail "adversary_pinned_tools_are_checked: the step 'Install cosign' does not pin cosign 3.1.6 at $cosign_sha256: $(cat "$work/steps/cosign-sign.yml")"
cases=$((cases + 1))
[ "$(grep -c 'sigstore/cosign/releases' "$workflow")" -eq 3 ] && [ "$(grep -c 'sigstore/cosign/releases' "$work/steps/cosign-sign.yml")" -eq 1 ] ||
    fail "adversary_pinned_tools_are_checked: a step other than the three 'Install cosign' fetches cosign"
for name in $(sed -n '/^jobs:$/,$p' "$workflow" | sed -n 's/^  \([a-z][a-z0-9-]*\):$/\1/p'); do
    if job "$name" | grep -Eq '^ *cosign (sign|verify)|[ (]cosign (sign|verify)'; then
        cases=$((cases + 1))
        [ -s "$work/steps/cosign-$name.yml" ] ||
            fail "adversary_pinned_tools_are_checked: the $name job runs cosign without the step 'Install cosign'"
    fi
done
cases=$((cases + 1))
unpinned=$(grep -E '^ *(- )?uses: ' "$workflow" | grep -Ev '@[0-9a-f]{40}( # .*)?$' || true)
[ -z "$unpinned" ] || fail "adversary_pinned_tools_are_checked: a uses: is not pinned by a 40-hex commit: $unpinned"
cases=$((cases + 1))
attests=$(grep -E '^ *(- )?uses: actions/attest-build-provenance@' "$workflow" || true)
[ "$(printf '%s\n' "$attests" | grep -c "uses: actions/attest-build-provenance@$attest_commit # v4.2.2$")" -eq 2 ] &&
    [ "$(printf '%s\n' "$attests" | grep -c '')" -eq 2 ] ||
    fail "adversary_pinned_tools_are_checked: actions/attest-build-provenance is not used twice at $attest_commit (v4.2.2): $attests"
# The step's run block on a curl stub that writes cosign-download, with the pin set to the sha256
# of the stub's download, then with one byte of the download changed.
step_script sign "Install cosign" "$work/steps/install-cosign.sh"
mkdir -p "$work/fetchtools"
printf '#!%s\nrec=%s\n' "$shell" "$work/rec" >"$work/fetchtools/curl"
cat >>"$work/fetchtools/curl" <<'STUB'
printf '%s\n' "$*" >>"$rec/fetch-log"
out=""
while [ $# -gt 0 ]; do
    case $1 in --output) out=$2; shift 2 ;; *) shift ;; esac
done
[ -n "$out" ] || exit 2
cp "$rec/cosign-download" "$out"
STUB
chmod 755 "$work/fetchtools/curl"
printf '#!/bin/sh\necho ran >>"%s/cosign-ran"\n' "$work/rec" >"$work/rec/cosign-download"
pin=$(sha256sum <"$work/rec/cosign-download" | cut -d ' ' -f 1)
install_cosign() {
    rm -rf "$work/install"
    mkdir -p "$work/install"
    : >"$work/install/path"
    rm -f "$work/rec/cosign-ran" "$work/rec/fetch-log"
    (PATH="$work/fetchtools:$PATH" RUNNER_TEMP=$work/install GITHUB_PATH=$work/install/path COSIGN_VERSION=3.1.6 \
        COSIGN_SHA256=$pin bash "$work/steps/install-cosign.sh" >"$work/install/out" 2>&1)
}
cases=$((cases + 1))
if install_cosign; then
    [ -s "$work/rec/cosign-ran" ] && [ -s "$work/install/path" ] &&
        grep -Fq 'https://github.com/sigstore/cosign/releases/download/v3.1.6/cosign-linux-amd64' "$work/rec/fetch-log" ||
        fail "adversary_pinned_tools_are_checked: the step with a matching download does not fetch cosign 3.1.6, put it on PATH and run it"
else
    fail "adversary_pinned_tools_are_checked: the step fails on a download that matches its pin: $(cat "$work/install/out")"
fi
sed 's/ran/rAn/' "$work/rec/cosign-download" >"$work/rec/cosign-changed"
mv "$work/rec/cosign-changed" "$work/rec/cosign-download"
cases=$((cases + 1))
! install_cosign && [ ! -e "$work/rec/cosign-ran" ] && [ ! -s "$work/install/path" ] ||
    fail "adversary_pinned_tools_are_checked: the step runs or installs a cosign download with one byte changed"

# adversary_backfill_verifies_at_main: publish's verification step, on the assets downloaded back
# from the page, passes cosign the release workflow at refs/heads/main as the identity on a
# backfill (workflow_dispatch) and at refs/tags/<tag> on a tag push, and fails the run when a
# check fails. Its copy of one archive with one byte changed must fail both cosign and gh.
step_script publish "Verify the signatures" "$work/steps/verify.sh"
tagged=$(printf '%040d' 7)
dispatched=$(printf '%040d' 8)
# A signed release of 0.26.0 on the page: the bundles of sign's step, every asset attested, and
# the image's digest from IMAGES.
on_page() {
    signed "$1" >/dev/null 2>&1 || return 1
    rm -rf "$work/rec/page"
    mkdir -p "$work/rec/page"
    cp "$work/dist/"* "$work/rec/page/"
    (cd "$work/rec/page" && for asset in $(assets_of "$1"); do cksum <"$asset"; done) >"$work/rec/attested"
    printf '%s\n' "$hex" >>"$work/rec/attested"
}
verify_run() {
    rm -rf "$work/verify"
    mkdir -p "$work/verify"
    rm -f "$work/rec/cosign-log"
    (cd "$work/verify" && PATH="$work/ghtools:$work/sigtools:$PATH" RUNNER_TEMP=$work/verify GH_REPO=beyond10x/spindle \
        TAG=0.26.0 COMMIT=$tagged GITHUB_SHA=$2 GITHUB_EVENT_NAME=$3 IMAGES_EXPECTED=$4 IMAGE=ghcr.io/beyond10x/spindle \
        GITHUB_STEP_SUMMARY=$work/verify/summary bash "$1" >"$work/verify/out" 2>&1)
}
# Passes when the step verifies a backfill at refs/heads/main and a tag push at the tag's ref,
# every cosign check naming that identity, and refuses an identity it is not given.
verifies_at_ref() {
    step=$1
    for row in "workflow_dispatch $dispatched refs/heads/main" "push $tagged refs/tags/0.26.0"; do
        set -- $row
        echo "$2" >"$work/rec/attested-commit"
        verify_run "$step" "$2" "$1" true || { echo "the step fails on a $1 run: $(cat "$work/verify/out")"; return 1; }
        identity="--certificate-identity https://github.com/beyond10x/spindle/.github/workflows/release.yml@$3 --certificate-oidc-issuer https://token.actions.githubusercontent.com"
        calls=$(grep -E '^verify(-blob)? ' "$work/rec/cosign-log" 2>/dev/null || true)
        [ "$(grep -cE '^verify(-blob)? ' "$work/rec/cosign-log" 2>/dev/null || true)" = 10 ] ||
            { echo "a $1 run calls cosign verify $(grep -cE '^verify(-blob)? ' "$work/rec/cosign-log" 2>/dev/null || true) times, not 8 assets, the changed archive and the image: $(printf '%s' "$calls" | tr '\n' ';')"; return 1; }
        [ -z "$(printf '%s\n' "$calls" | grep -Fv -- "$identity")" ] ||
            { echo "a $1 run passes cosign another identity than $3: $(printf '%s' "$calls" | tr '\n' ';')"; return 1; }
    done
}
cases=$((cases + 1))
if ! on_page true; then
    fail "adversary_backfill_verifies_at_main: no signed release to put on the page: $(cat "$work/sign.out")"
else
    why=$(verifies_at_ref "$work/steps/verify.sh") || fail "adversary_backfill_verifies_at_main: $why"
    for swap in 's|refs/heads/main|refs/tags/${TAG}|' 's|refs/tags/${TAG}|refs/heads/main|'; do
        sed "$swap" "$work/steps/verify.sh" >"$work/steps/verify-swapped.sh"
        cases=$((cases + 1))
        if cmp -s "$work/steps/verify.sh" "$work/steps/verify-swapped.sh"; then
            fail "adversary_backfill_verifies_at_main: the step has no ref to swap with '$swap'"
        elif verifies_at_ref "$work/steps/verify-swapped.sh" >/dev/null; then
            fail "adversary_backfill_verifies_at_main: a step that passes the other ref ('$swap') passes"
        fi
    done
    # The run fails when a check fails: an attestation naming another commit, a bundle that does
    # not match its asset, a check on the changed archive that passes, an event with no identity.
    echo "$dispatched" >"$work/rec/attested-commit"
    cases=$((cases + 1))
    ! verify_run "$work/steps/verify.sh" "$tagged" push true ||
        fail "adversary_backfill_verifies_at_main: a tag push passes an attestation that names another commit"
    echo "$tagged" >"$work/rec/attested-commit"
    cp "$work/rec/page/SHA256SUMS.sigstore.json" "$work/rec/page/b10x-spindle-0.26.0.cdx.json.sigstore.json" 2>/dev/null || true
    cases=$((cases + 1))
    ! verify_run "$work/steps/verify.sh" "$tagged" push true ||
        fail "adversary_backfill_verifies_at_main: a release passes whose SBOM bundle does not match the SBOM"
    on_page true >/dev/null 2>&1 || true
    # cosign and gh that pass anything: the changed archive must then fail the step.
    mkdir -p "$work/lenient"
    printf '#!%s\necho "Verified OK"\n' "$shell" >"$work/lenient/cosign"
    printf '#!%s\nrec=%s\nreal=%s\n' "$shell" "$work/rec" "$work/ghtools/gh" >"$work/lenient/gh"
    cat >>"$work/lenient/gh" <<'STUB'
case "$1 $2" in
    "attestation verify")
        printf '[{"verificationResult":{"signature":{"certificate":{"buildSignerURI":"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/%s","sourceRepositoryDigest":"%s"}}}}]\n' "$TAG" "$(cat "$rec/attested-commit")"
        ;;
    *) exec "$real" "$@" ;;
esac
STUB
    chmod 755 "$work/lenient/cosign" "$work/lenient/gh"
    cases=$((cases + 1))
    ! (cd "$work/verify" && PATH="$work/lenient:$PATH" RUNNER_TEMP=$work/verify GH_REPO=beyond10x/spindle TAG=0.26.0 \
        COMMIT=$tagged GITHUB_SHA=$tagged GITHUB_EVENT_NAME=push IMAGES_EXPECTED=true IMAGE=ghcr.io/beyond10x/spindle \
        GITHUB_STEP_SUMMARY=$work/verify/summary bash "$work/steps/verify.sh" >"$work/verify/out" 2>&1) ||
        fail "adversary_backfill_verifies_at_main: the step passes though cosign and gh verify the archive with one byte changed"
    for event in pull_request schedule; do
        cases=$((cases + 1))
        ! verify_run "$work/steps/verify.sh" "$tagged" "$event" true ||
            fail "adversary_backfill_verifies_at_main: the step verifies a $event run against some identity"
    done
    cases=$((cases + 1))
    verify_run "$work/steps/verify.sh" "$tagged" push true || true
    grep -Fq '$ cosign verify-blob --bundle SHA256SUMS.sigstore.json' "$work/verify/summary" &&
        grep -Fq '$ gh attestation verify oci://ghcr.io/beyond10x/spindle:0.26.0@sha256:' "$work/verify/summary" ||
        fail "adversary_backfill_verifies_at_main: the step summary does not hold each command: $(head -c 600 "$work/verify/summary")"
    # D-U1-r2: every attestation is signed by release.yml at refs/heads/main or at this tag's ref,
    # each at the tag's ref names the tagged commit, and one names the commit expected for the run
    # (the tagged commit on a tag push, github.sha on a backfill). An attestation is
    # <commit>@<ref>; the run is a tag push of 0.26.0 at T or a backfill from main at B; A is an
    # earlier backfill's commit of main, O any other commit.
    earlier=$(printf '%040d' 9)
    other=$(printf '%040d' 6)
    for row in \
        "workflow_dispatch $dispatched pass $tagged@refs/tags/0.26.0 $dispatched@refs/heads/main" \
        "workflow_dispatch $dispatched pass $dispatched@refs/heads/main" \
        "workflow_dispatch $dispatched pass $earlier@refs/heads/main $dispatched@refs/heads/main" \
        "workflow_dispatch $dispatched pass $tagged@refs/tags/0.26.0 $earlier@refs/heads/main $dispatched@refs/heads/main" \
        "workflow_dispatch $dispatched fail $tagged@refs/tags/0.26.0" \
        "workflow_dispatch $dispatched fail $earlier@refs/heads/main" \
        "workflow_dispatch $dispatched fail $dispatched@refs/heads/main $other@refs/heads/feature" \
        "workflow_dispatch $dispatched fail $dispatched@refs/heads/main $tagged@refs/tags/0.25.0" \
        "workflow_dispatch $dispatched fail $dispatched@refs/heads/main $other@refs/tags/0.26.0" \
        "workflow_dispatch $dispatched fail $dispatched@refs/heads/feature" \
        "push $tagged pass $tagged@refs/tags/0.26.0" \
        "push $tagged pass $tagged@refs/tags/0.26.0 $earlier@refs/heads/main" \
        "push $tagged fail $tagged@refs/tags/0.26.0 $other@refs/tags/0.26.0" \
        "push $tagged fail $tagged@refs/tags/0.26.0 $other@refs/heads/feature" \
        "push $tagged fail $tagged@refs/tags/0.26.1" \
        "push $tagged fail $other@refs/tags/0.26.0" \
        "push $tagged fail $earlier@refs/heads/main"; do
        set -- $row
        event=$1
        sha=$2
        want=$3
        shift 3
        : >"$work/rec/attested-commit"
        for attestation in "$@"; do
            printf '%s %s\n' "${attestation%@*}" "${attestation#*@}" >>"$work/rec/attested-commit"
        done
        cases=$((cases + 1))
        if verify_run "$work/steps/verify.sh" "$sha" "$event" true; then got=pass; else got=fail; fi
        [ "$got" = "$want" ] ||
            fail "adversary_backfill_verifies_at_main: a $event run at $sha whose attestations are '$*' should $want and does $got: $(tail -n 3 "$work/verify/out" | tr '\n' ' ')"
    done
    echo "$tagged" >"$work/rec/attested-commit"
fi

# adversary_backfill_verifies_at_main, the ref: a workflow_dispatch run from any ref but
# refs/heads/main stops in provenance's first step, before anything is built, signed or uploaded;
# a tag push and a pull request pass it.
step_script provenance "A backfill runs the workflow from main" "$work/steps/from-main.sh"
cases=$((cases + 1))
[ "$(job provenance | grep -m 1 '^      - ')" = "      - name: A backfill runs the workflow from main" ] ||
    fail "adversary_backfill_verifies_at_main: provenance does not start with the step 'A backfill runs the workflow from main'"
for row in "workflow_dispatch refs/heads/main pass" "workflow_dispatch refs/heads/feature fail" \
    "workflow_dispatch refs/tags/0.26.0 fail" "workflow_dispatch refs/heads/main2 fail" "workflow_dispatch '' fail" \
    "push refs/tags/0.26.0 pass" "pull_request refs/pull/1/merge pass"; do
    set -- $row
    [ "$2" != "''" ] || set -- "$1" "" "$3"
    cases=$((cases + 1))
    if (GITHUB_EVENT_NAME=$1 GITHUB_REF=$2 GITHUB_STEP_SUMMARY=$work/from-main.summary \
        bash "$work/steps/from-main.sh" >/dev/null 2>&1); then got=pass; else got=fail; fi
    [ "$got" = "$3" ] ||
        fail "adversary_backfill_verifies_at_main: a $1 run from '$2' should $3 provenance's first step and does $got"
done

# --- adversary_w34_u1 ------------------------------------------------------------------------
# Adversarial cases for story:release-artifacts-signed (wave 34, unit U1), added after the unit's
# own cases were green. Each case is named in its fail message.
w34u1=$work/adversary-w34-u1
mkdir -p "$w34u1/latefail" "$w34u1/twice"

# adversary_w34_u1_sign_fails_when_cosign_fails_late: a cosign sign-blob that writes the bundle
# and then exits non-zero (as a signing that fails after the bundle is on disk) fails sign's
# signing step. The step's `test -s` after cosign does not catch this; only the exit status does,
# so a copy of the step with `|| true` after sign-blob must be caught.
printf '#!%s\nreal=%s\n' "$shell" "$work/sigtools/cosign" >"$w34u1/latefail/cosign"
cat >>"$w34u1/latefail/cosign" <<'STUB'
status=0
"$real" "$@" || status=$?
for last in "$@"; do :; done
if [ "$1" = sign-blob ] && [ "$(basename "$last")" = b10x-spindle-0.26.0.cdx.json ]; then
    echo "stub cosign: bundle written, then the signing failed" >&2
    exit 1
fi
exit "$status"
STUB
chmod 755 "$w34u1/latefail/cosign"
# Passes when the step fails on a cosign that fails late on the SBOM.
w34u1_sign_refuses_late_failure() {
    sums true IMAGES >/dev/null 2>&1 || { echo "no checked artifacts to sign: $(cat "$work/sums.out")"; return 1; }
    rm -rf "$w34u1/signrun"
    mkdir -p "$w34u1/signrun"
    if (cd "$work/dist" && PATH="$w34u1/latefail:$work/sigtools:$PATH" RUNNER_TEMP=$w34u1/signrun \
        GITHUB_STEP_SUMMARY=$w34u1/signrun/summary bash "$1" >"$w34u1/signrun/out" 2>&1); then
        echo "the step passes though cosign sign-blob exits 1 on the SBOM after writing its bundle"
        return 1
    fi
}
cases=$((cases + 1))
why=$(w34u1_sign_refuses_late_failure "$work/steps/sign.sh") ||
    fail "adversary_w34_u1_sign_fails_when_cosign_fails_late: $why"
sed 's/^\( *cosign sign-blob .*\)$/\1 || true/' "$work/steps/sign.sh" >"$w34u1/sign-or-true.sh"
cases=$((cases + 1))
if cmp -s "$work/steps/sign.sh" "$w34u1/sign-or-true.sh"; then
    fail "adversary_w34_u1_sign_fails_when_cosign_fails_late: the step has no 'cosign sign-blob' line to append || true to"
elif w34u1_sign_refuses_late_failure "$w34u1/sign-or-true.sh" >/dev/null; then
    fail "adversary_w34_u1_sign_fails_when_cosign_fails_late: a step with || true after cosign sign-blob passes the case"
fi

# adversary_w34_u1_guard_quoted_parens: the accepted guard forms allow no || outside parentheses.
# A parenthesis inside a string literal is not a parenthesis of the expression, so
#   ${{ github.event_name != 'pull_request' && '(' || true || ')' }}
# is true on a pull_request event (false && '(' || true || ')' is true) and must be refused.
awk '
    /^  [a-z][a-z0-9_-]*:$/ { job = $1 }
    /^[^ ]/ { job = "" }
    job == "sign:" && /^    if:/ { print "    if: ${{ github.event_name != '"'"'pull_request'"'"' && '"'"'('"'"' || true || '"'"')'"'"' }}"; next }
    { print }
' "$workflow" >"$w34u1/quoted-parens.yml"
cases=$((cases + 1))
if cmp -s "$workflow" "$w34u1/quoted-parens.yml"; then
    fail "adversary_w34_u1_guard_quoted_parens: the copy is release.yml unchanged"
elif id_token_breach "$w34u1/quoted-parens.yml" >/dev/null; then
    fail "adversary_w34_u1_guard_quoted_parens: a copy of release.yml whose sign job runs on a pull request (if: $(sed -n '/^  sign:$/,/^    if:/s/^    if: //p' "$w34u1/quoted-parens.yml")) passes adversary_id_token_only_on_signing_jobs"
fi

# adversary_w34_u1_backfill_only_from_main: a backfill is signed by the workflow at
# refs/heads/main (D6 A), and publish verifies it only at that ref, after the upload, which is
# never replaced. A workflow_dispatch run from any other ref (a branch or a tag picked in "Use
# workflow from") must stop before anything is signed: provenance, or both sign and
# image-manifest, compare github.ref (GITHUB_REF) with refs/heads/main.
w34u1_ref_guard() {
    job "$1" | grep -Eq '(github\.ref|GITHUB_REF)[^_a-z].*refs/heads/main|refs/heads/main.*(github\.ref|GITHUB_REF)([^_a-z]|$)'
}
cases=$((cases + 1))
w34u1_ref_guard provenance || { w34u1_ref_guard sign && w34u1_ref_guard image-manifest; } ||
    fail "adversary_w34_u1_backfill_only_from_main: nothing before sign or image-manifest refuses a workflow_dispatch run whose ref is not refs/heads/main; its assets are signed as release.yml@<that ref>, uploaded, and only then fail publish's verification"

# adversary_w34_u1_backfill_keeps_the_tag_runs_attestation: a backfill of a release whose tag
# run attested the image and then stopped before the upload (the image tag is then left as it
# is, so IMAGES names the same digest) finds two attestations of the image: the tag run's, at the
# tagged commit, and its own, at main's. D6 A accepts either ref, so the step passes.
tagged=$(printf '%040d' 7)
dispatched=$(printf '%040d' 8)
printf '#!%s\nreal=%s\n' "$shell" "$work/ghtools/gh" >"$w34u1/twice/gh"
printf 'tagged=%s\ndispatched=%s\n' "$tagged" "$dispatched" >>"$w34u1/twice/gh"
cat >>"$w34u1/twice/gh" <<'STUB'
case "$1 $2 $3" in
    "attestation verify oci://"*)
        "$real" "$@" >/dev/null || exit $?
        for signed in "$tagged refs/tags/0.26.0" "$dispatched refs/heads/main"; do commit=${signed% *}
            printf '{"verificationResult":{"signature":{"certificate":{"buildSignerURI":"https://github.com/beyond10x/spindle/.github/workflows/release.yml@%s","sourceRepositoryDigest":"%s"}}}}\n' "${signed#* }" "$commit"
        done | sed -n '1s/^/[/; $!s/$/,/; $s/$/]/; p'
        ;;
    *) exec "$real" "$@" ;;
esac
STUB
chmod 755 "$w34u1/twice/gh"
cases=$((cases + 1))
if ! on_page true; then
    fail "adversary_w34_u1_backfill_keeps_the_tag_runs_attestation: no signed release to put on the page: $(cat "$work/sign.out")"
else
    echo "$dispatched" >"$work/rec/attested-commit"
    rm -rf "$work/verify"
    mkdir -p "$work/verify"
    (cd "$work/verify" && PATH="$w34u1/twice:$work/sigtools:$PATH" RUNNER_TEMP=$work/verify GH_REPO=beyond10x/spindle \
        TAG=0.26.0 COMMIT=$tagged GITHUB_SHA=$dispatched GITHUB_EVENT_NAME=workflow_dispatch IMAGES_EXPECTED=true \
        IMAGE=ghcr.io/beyond10x/spindle GITHUB_STEP_SUMMARY=$work/verify/summary bash "$work/steps/verify.sh" \
        >"$work/verify/out" 2>&1) ||
        fail "adversary_w34_u1_backfill_keeps_the_tag_runs_attestation: a backfill fails on the image's attestation from the tag run: $(grep -A3 'oci://' "$work/verify/summary" | tr '\n' ' ')"
fi

# --- adversary_w34_u1_r2 ---------------------------------------------------------------------
# Round 2 of the adversarial cases for story:release-artifacts-signed (wave 34, unit U1), against
# the fixes of round 1: the guard parser, the ref step and the commit rule.
r2=$work/adversary-w34-u1-r2
mkdir -p "$r2/gh"

# adversary_w34_u1_r2_guard_continued_line: a plain YAML scalar goes on over the next, deeper
# indented line, so
#     if: ${{ github.event_name != 'pull_request' && ... }}
#       && needs.provenance.result == 'success'
# is one value, `${{ ... }} && needs...`: text outside ${{ }} makes the runner evaluate the if as
# a format() string, which is never empty and so always true, on a pull_request event too. The
# accepted guard forms say nothing may follow the closing }}; a copy of release.yml that wraps
# sign's or image-manifest's if that way must fail adversary_id_token_only_on_signing_jobs.
for r2_job in sign image-manifest; do
    awk -v holder="$r2_job:" '
        /^  [a-z][a-z0-9_-]*:$/ { job = $1 }
        /^[^ ]/ { job = "" }
        { print }
        job == holder && /^    if:/ { print "      && needs.provenance.result == '"'"'success'"'"'" }
    ' "$workflow" >"$r2/continued-$r2_job.yml"
    cases=$((cases + 1))
    if cmp -s "$workflow" "$r2/continued-$r2_job.yml"; then
        fail "adversary_w34_u1_r2_guard_continued_line: the copy of $r2_job is release.yml unchanged"
    elif id_token_breach "$r2/continued-$r2_job.yml" >/dev/null; then
        fail "adversary_w34_u1_r2_guard_continued_line: a copy of release.yml whose $r2_job if goes on over a second line after its }} (always true, on a pull request too) passes adversary_id_token_only_on_signing_jobs"
    fi
done

# adversary_w34_u1_r2_escaped_permission_key: a double-quoted YAML key or value may spell a
# character as an escape; "id\x2dtoken" is the key id-token and "write\x2dall" the value
# write-all. A copy of release.yml that gives the ui job, which runs on a pull request, either of
# them must fail adversary_id_token_only_on_signing_jobs.
for kind in key value; do
    awk -v kind="$kind" '
        { print }
        kind == "key" && $0 == "  ui:" { print "    permissions:"; print "      contents: read"; print "      \"id\\x2dtoken\": write" }
        kind == "value" && $0 == "  ui:" { print "    permissions: \"write\\x2dall\"" }
    ' "$workflow" >"$r2/escaped-$kind.yml"
    cases=$((cases + 1))
    if cmp -s "$workflow" "$r2/escaped-$kind.yml"; then
        fail "adversary_w34_u1_r2_escaped_permission_key: the copy '$kind' is release.yml unchanged"
    elif id_token_breach "$r2/escaped-$kind.yml" >/dev/null; then
        fail "adversary_w34_u1_r2_escaped_permission_key: a copy of release.yml whose ui job holds $(grep -F 'x2d' "$r2/escaped-$kind.yml" | tr -s ' ') passes adversary_id_token_only_on_signing_jobs"
    fi
done

# adversary_w34_u1_r2_ref_step_always_runs: the step "A backfill runs the workflow from main"
# stops a dispatch from another ref only if its failure fails provenance. A step-level if, a
# continue-on-error on the step or on provenance lets the run go on to sign; none may be there.
# The predicate is checked on release.yml and on a copy with each of the three.
r2_ref_step_binds() {
    first=$(sed -n '/^  provenance:$/,/^  [a-z][a-z-]*:$/p' "$1" | awk '
        /^      - / { n++ }
        n == 1 { print }
        n > 1 { exit }
    ')
    [ "$(printf '%s\n' "$first" | head -n 1)" = "      - name: A backfill runs the workflow from main" ] || return 1
    ! printf '%s\n' "$first" | grep -Eq '^        (if|continue-on-error):' || return 1
    ! sed -n '/^  provenance:$/,/^  [a-z][a-z-]*:$/p' "$1" | grep -Eq '^    (if|continue-on-error):'
}
cases=$((cases + 1))
r2_ref_step_binds "$workflow" ||
    fail "adversary_w34_u1_r2_ref_step_always_runs: provenance's first step is not 'A backfill runs the workflow from main', or it or provenance carries an if or continue-on-error"
for kind in step-if step-continue job-continue; do
    awk -v kind="$kind" '
        { print }
        kind == "step-if" && $0 == "      - name: A backfill runs the workflow from main" { print "        if: ${{ github.event_name != '"'"'workflow_dispatch'"'"' }}" }
        kind == "step-continue" && $0 == "      - name: A backfill runs the workflow from main" { print "        continue-on-error: true" }
        kind == "job-continue" && $0 == "  provenance:" { print "    continue-on-error: true" }
    ' "$workflow" >"$r2/ref-$kind.yml"
    cases=$((cases + 1))
    if cmp -s "$workflow" "$r2/ref-$kind.yml"; then
        fail "adversary_w34_u1_r2_ref_step_always_runs: the copy '$kind' is release.yml unchanged"
    elif r2_ref_step_binds "$r2/ref-$kind.yml"; then
        fail "adversary_w34_u1_r2_ref_step_always_runs: a copy of release.yml with '$kind' passes"
    fi
done

# adversary_w34_u1_r2_commit_rule_fails_closed: publish's verification fails a tag push whose
# every other check passes when gh's JSON names no commit, is an empty list, is not a list of
# attestations or does not parse; the same run with one attestation of the tagged commit passes.
printf '#!%s\nreal=%s\njson=%s\n' "$shell" "$work/ghtools/gh" "$r2/gh/json" >"$r2/gh/gh"
cat >>"$r2/gh/gh" <<'STUB'
case "$1 $2" in
    "attestation verify")
        "$real" "$@" >/dev/null || exit $?
        cat "$json"
        ;;
    *) exec "$real" "$@" ;;
esac
STUB
chmod 755 "$r2/gh/gh"
r2_verify_with() {
    printf '%s\n' "$1" >"$r2/gh/json"
    rm -rf "$work/verify"
    mkdir -p "$work/verify"
    (cd "$work/verify" && PATH="$r2/gh:$work/sigtools:$PATH" RUNNER_TEMP=$work/verify GH_REPO=beyond10x/spindle \
        TAG=0.26.0 COMMIT=$tagged GITHUB_SHA=$tagged GITHUB_EVENT_NAME=push IMAGES_EXPECTED=true \
        IMAGE=ghcr.io/beyond10x/spindle GITHUB_STEP_SUMMARY=$work/verify/summary bash "$work/steps/verify.sh" \
        >"$work/verify/out" 2>&1)
}
cases=$((cases + 1))
if ! on_page true; then
    fail "adversary_w34_u1_r2_commit_rule_fails_closed: no signed release to put on the page: $(cat "$work/sign.out")"
elif ! r2_verify_with "[{\"verificationResult\":{\"signature\":{\"certificate\":{\"buildSignerURI\":\"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/0.26.0\",\"sourceRepositoryDigest\":\"$tagged\"}}}}]"; then
    fail "adversary_w34_u1_r2_commit_rule_fails_closed: a tag push with one attestation of the tagged commit fails: $(tail -n 3 "$work/verify/out" | tr '\n' ' ')"
else
    for json in '[]' 'null' '{}' '[{}]' 'not json' '' \
        '[{"verificationResult":{"signature":{"certificate":{"sourceRepositoryDigest":null}}}}]' \
        "{\"verificationResult\":{\"signature\":{\"certificate\":{\"sourceRepositoryDigest\":\"$tagged\"}}}}"; do
        cases=$((cases + 1))
        ! r2_verify_with "$json" ||
            fail "adversary_w34_u1_r2_commit_rule_fails_closed: a tag push passes when gh attestation verify prints '$json'"
    done
fi
echo "$tagged" >"$work/rec/attested-commit"

# --- adversary_w34_u1_r3 ---------------------------------------------------------------------
# Round 3 of the adversarial cases for story:release-artifacts-signed (wave 34, unit U1), against
# the fixes of round 2: the signer rule D-U1-r2 in publish's verification, and the permission
# check's spelled and quoted keys.
r3=$work/adversary-w34-u1-r3
mkdir -p "$r3"
r3_uri=https://github.com/beyond10x/spindle/.github/workflows/release.yml
# One attestation as gh attestation verify prints it: the signer as a JSON value, the commit.
r3_att() {
    printf '{"verificationResult":{"signature":{"certificate":{"buildSignerURI":%s,"sourceRepositoryDigest":"%s"}}}}' "$1" "$2"
}
# publish's verification on a release of 0.26.0 tagged at $tagged, run on a $1 event at commit $2,
# with gh attestation verify printing $3 for every asset and the image.
r3_verify() {
    printf '%s\n' "$3" >"$r2/gh/json"
    rm -rf "$work/verify"
    mkdir -p "$work/verify"
    (cd "$work/verify" && PATH="$r2/gh:$work/sigtools:$PATH" RUNNER_TEMP=$work/verify GH_REPO=beyond10x/spindle \
        TAG=0.26.0 COMMIT=$tagged GITHUB_SHA=$2 GITHUB_EVENT_NAME=$1 IMAGES_EXPECTED=true \
        IMAGE=ghcr.io/beyond10x/spindle GITHUB_STEP_SUMMARY=$work/verify/summary bash "$work/steps/verify.sh" \
        >"$work/verify/out" 2>&1 </dev/null)
}

# adversary_w34_u1_r3_signer_is_the_exact_uri: D-U1-r2 accepts a signer only when it is
# release.yml of this repository at refs/heads/main or at refs/tags/<the tag>, byte for byte. Beside
# an attestation that passes on its own, one signed by another repository, another workflow file,
# a ref that only starts or ends like the accepted one, the accepted URI in another case, a tag
# whose dots are read as any character, or a signer that is no string fails a tag push and a
# backfill. Each names the tagged commit, which the rule accepts from either signer, so only the
# signer can refuse it.
r3_good_push=$(r3_att "\"$r3_uri@refs/tags/0.26.0\"" "$tagged")
r3_good_backfill="$(r3_att "\"$r3_uri@refs/heads/main\"" "$dispatched"),$(r3_att "\"$r3_uri@refs/tags/0.26.0\"" "$tagged")"
cat >"$r3/signers" <<'SIGNERS'
"https://github.com/beyond10x/spindle-fork/.github/workflows/release.yml@refs/tags/0.26.0"
"https://github.com/beyond10x/spindl/.github/workflows/release.yml@refs/heads/main"
"https://github.com/other/spindle/.github/workflows/release.yml@refs/heads/main"
"https://github.com/beyond10x/spindle/.github/workflows/ci.yml@refs/tags/0.26.0"
"https://github.com/beyond10x/spindle/.github/workflows/release.yaml@refs/heads/main"
"https://github.com/beyond10x/spindle/.github/workflows/nested/release.yml@refs/heads/main"
"https://github.com/beyond10x/spindle/.github/workflows/xrelease.yml@refs/heads/main"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main-x"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/mainx"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main/x"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main?ref=x"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main "
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main\n"
" https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main"
"xhttps://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main"
"http://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/0.26.0x"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/0.26.00"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/0.26.0-rc.1"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/0.26.0/x"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/0.26."
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/0x26x0"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/10.26.0"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/tags/0.26.0@refs/heads/main"
"https://github.com/Beyond10x/spindle/.github/workflows/release.yml@refs/heads/main"
"https://github.com/beyond10x/Spindle/.github/workflows/release.yml@refs/tags/0.26.0"
"https://github.com/beyond10x/spindle/.github/workflows/Release.yml@refs/heads/main"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/Main"
"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/Tags/0.26.0"
"HTTPS://GITHUB.COM/BEYOND10X/SPINDLE/.GITHUB/WORKFLOWS/RELEASE.YML@REFS/HEADS/MAIN"
""
null
["https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main"]
{"uri":"https://github.com/beyond10x/spindle/.github/workflows/release.yml@refs/heads/main"}
SIGNERS
cases=$((cases + 1))
if ! on_page true; then
    fail "adversary_w34_u1_r3_signer_is_the_exact_uri: no signed release to put on the page: $(cat "$work/sign.out")"
elif ! r3_verify push "$tagged" "[$r3_good_push]"; then
    fail "adversary_w34_u1_r3_signer_is_the_exact_uri: a tag push with one attestation at the tag's ref of the tagged commit fails: $(tail -n 3 "$work/verify/out" | tr '\n' ' ')"
elif ! r3_verify workflow_dispatch "$dispatched" "[$r3_good_backfill]"; then
    fail "adversary_w34_u1_r3_signer_is_the_exact_uri: a backfill with its own attestation and the tag run's fails: $(tail -n 3 "$work/verify/out" | tr '\n' ' ')"
else
    while IFS= read -r r3_signer; do
        r3_bad=$(r3_att "$r3_signer" "$tagged")
        # The rule reads the signer alike on both events; a backfill runs the signers that look
        # like its own, refs/heads/main.
        for r3_run in "push $tagged $r3_good_push" "workflow_dispatch $dispatched $r3_good_backfill"; do
            set -- $r3_run
            case "$1 $r3_signer" in workflow_dispatch*refs/heads/main*) ;; workflow_dispatch*) continue ;; esac
            cases=$((cases + 1))
            ! r3_verify "$1" "$2" "[$3,$r3_bad]" ||
                fail "adversary_w34_u1_r3_signer_is_the_exact_uri: a $1 run passes with an attestation signed by $r3_signer"
        done
    done <"$r3/signers"
fi

# adversary_w34_u1_r3_one_json_document: gh attestation verify --format json prints one JSON
# array. jq -e reads every document in its input and exits on the last one alone, so output of
# two documents, a refused one and then one that passes, must still fail the run, as any output
# that is not one list of attestations does (adversary_w34_u1_r2_commit_rule_fails_closed).
r3_foreign=$(r3_att '"https://github.com/other/spindle/.github/workflows/release.yml@refs/tags/0.26.0"' "$(printf '%040d' 6)")
for r3_json in "[$r3_foreign]
[$r3_good_push]" "[]
[$r3_good_push]" "null [$r3_good_push]"; do
    cases=$((cases + 1))
    ! r3_verify push "$tagged" "$r3_json" ||
        fail "adversary_w34_u1_r3_one_json_document: a tag push passes when gh attestation verify prints two documents, the last one passing: $(printf '%s' "$r3_json" | head -c 160 | tr '\n' ' ')"
done
echo "$tagged" >"$work/rec/attested-commit"

# adversary_w34_u1_r3_permission_at_any_depth: the escape "id\x2dtoken" is refused only on lines
# the check reads as a permission block, at the indentation release.yml uses (a job's keys at 4
# spaces, permissions at 6), and a quoted key only up to 8 spaces. YAML takes any deeper indentation
# and flow mappings: a job whose keys sit at 8 spaces, or one written on a single line, gives a job
# with no if, which runs on a pull request, id-token: write. A copy of release.yml with either
# must fail adversary_id_token_only_on_signing_jobs.
for kind in deep flow; do
    {
        cat "$workflow"
        case $kind in
            deep) printf '%s\n' '  pr-signer:' '        runs-on: ubuntu-24.04' '        permissions:' \
                '          "id\x2dtoken": write' '        steps:' '          - run: "true"' ;;
            flow) printf '%s\n' '  pr-signer: {runs-on: ubuntu-24.04, permissions: {"id\x2dtoken": write}, steps: [{run: "true"}]}' ;;
        esac
    } >"$r3/permission-$kind.yml"
    cases=$((cases + 1))
    if id_token_breach "$r3/permission-$kind.yml" >/dev/null; then
        fail "adversary_w34_u1_r3_permission_at_any_depth: a copy of release.yml with a job '$kind' holding \"id\\x2dtoken\": write and no if passes adversary_id_token_only_on_signing_jobs"
    fi
done

# adversary_w34_u1_r3_facts_equal_under_each_awk: the permission check reads release.yml with the
# awk on PATH, which is gawk on one host and mawk on another (Debian and Ubuntu install mawk as
# awk). Every other awk found on PATH reads the same facts from release.yml and from each copy the
# check refuses.
for r3_awk in mawk gawk nawk original-awk; do
    command -v "$r3_awk" >/dev/null 2>&1 || continue
    for kind in top build if-removed or-true or-true-outside unparenthesised-or folded-if write-all flow attest-publish \
        target quoted-parens double-quoted-parens escaped-quote-parens unclosed-literal anchor-alias merge-key \
        explicit-key continued-after-blank; do
        mutant "$kind"
        cp "$work/mutant.yml" "$r3/mutant-$kind.yml"
    done
    for r3_copy in "$workflow" "$r3"/mutant-*.yml "$r2"/continued-*.yml "$r2"/escaped-*.yml; do
        cases=$((cases + 1))
        [ "$("$r3_awk" -f "$work/permissions.awk" "$r3_copy" 2>&1)" = "$(awk -f "$work/permissions.awk" "$r3_copy" 2>&1)" ] ||
            fail "adversary_w34_u1_r3_facts_equal_under_each_awk: $r3_awk reads other facts than awk from $(basename "$r3_copy")"
    done
done


# --- the artefact lane -----------------------------------------------------------------------
# story:kpi-release-artefact-figures: the kpi job holds the nine artefact sizes against
# kpi/baseline/artefact.json before anything is pushed, signed or uploaded. Each kpi_* predicate
# takes a copy of release.yml and passes on this tree; each copy kpi_mutant makes breaks one rule,
# differs from release.yml and must be refused by its predicate. The steps run on stub archives, a
# stub spindle-kpi and a git repository of three commits, so no case builds or reaches a network.
kpi=$work/kpi
mkdir -p "$kpi/tools"

# The text of job <name> in <file>, its key line to the next job's.
kjob() {
    sed -n "/^  $2:\$/,/^  [a-z][a-z-]*:\$/p" "$1"
}
# The step of job <name> in <file> whose text holds <string>, from its `- ` line to the next step.
kstep() {
    kjob "$1" "$2" | awk -v want="$3" '
        /^      - / || (NR > 1 && /^  [a-z]/) { if (found) { printf "%s", block; done = 1; exit } block = "" }
        { block = block $0 "\n" }
        !found && index($0, want) { found = 1 }
        END { if (found && !done) printf "%s", block }
    '
}
# The run block of that step into <out>; fails when it has none.
krun() {
    kstep "$1" "$2" "$3" | awk '
        /^        run: \|$/ { body = 1; next }
        body && /^          / { print substr($0, 11); next }
        body && /^$/ { print ""; next }
        body { exit }
    ' >"$4"
    [ -s "$4" ]
}
# One line per step of job <name> in <file>: its first line, " | ", its step-level if or none.
ksteps() {
    kjob "$1" "$2" | awk '
        function flush() { if (n) print head " | " (cond == "" ? "none" : cond) }
        /^      - / { flush(); n++; head = $0; cond = ""; next }
        NR > 1 && /^  [a-z]/ { exit }
        n && /^        if: / { cond = substr($0, 13) }
        END { flush() }
    '
}
held="\${{ steps.lane.outputs.held == 'true' }}"

# adversary_kpi_gates_publication: image-push, image-manifest, sign and publish each need kpi and
# end their if with its success, under a guard of an accepted form (no || outside parentheses).
kpi_gates_publication() {
    k_facts=$(awk -f "$work/permissions.awk" "$1")
    for k_name in image-push image-manifest sign publish; do
        kjob "$1" "$k_name" | grep -Eq '^    needs: \[(.*, )?kpi(, .*)?\]$' ||
            { echo "the $k_name job does not need kpi"; return 1; }
        kjob "$1" "$k_name" | grep -Eq "^    if: \\$\\{\\{ .* && needs\\.kpi\\.result == 'success' \\}\\}$" ||
            { echo "the $k_name job's if does not end with kpi's success"; return 1; }
        printf '%s\n' "$k_facts" | grep -Fqx "if $k_name 1" ||
            { echo "the $k_name job's if is not a guard of an accepted form"; return 1; }
    done
    # A kpi job, or any step of it, that may fail reports success to needs.kpi.result, so the four
    # jobs above would run on a red check; a quoted, escaped or flow-style key could spell that
    # unseen, so every key must be a plain word.
    ! kjob "$1" kpi | grep -v '^ *#' | grep -q 'continue-on-error' ||
        { echo "the kpi job or one of its steps carries continue-on-error"; return 1; }
    k_odd=$(printf '%s\n' "$k_facts" | grep -E '^(quoted-key|merge-key|explicit-key|continued|job-shape|spelled-key|flow-mapping) ' | tr '\n' ';')
    [ -z "$k_odd" ] || { echo "a key is quoted, merged, explicit, not a plain word or in flow style: $k_odd"; return 1; }
}
# The kpi job's env, exactly: every value a step reads comes from the job it describes, so no case
# that sets these itself can pass a copy that binds one otherwise.
kpi_env() {
    kjob "$1" kpi | awk '/^    env:$/ { on = 1; next } on && /^      / { print; next } on { exit }' >"$kpi/env"
    printf '%s\n' "      VERSION: \${{ needs.provenance.outputs.version }}" "      TAG: \${{ needs.provenance.outputs.tag }}" \
        "      COMMIT: \${{ needs.provenance.outputs.commit }}" "      IMAGE_RAN: \${{ needs.image.result == 'success' }}" \
        "      BASELINE_FROM_MAIN: \${{ github.event_name == 'workflow_dispatch' && inputs.baseline_from_main }}" >"$kpi/env-want"
    cmp -s "$kpi/env" "$kpi/env-want" ||
        { echo "the kpi job's env is not the provenance outputs, the image job's success and the backfill input: $(tr '\n' ';' <"$kpi/env")"; return 1; }
}

# adversary_kpi_needs_build_image_ui: the kpi job waits for the jobs whose output it measures.
kpi_needs() {
    for k_need in ui build image; do
        kjob "$1" kpi | grep -Eq "^    needs: \\[(.*, )?$k_need(, .*)?\\]$" ||
            { echo "the kpi job does not need $k_need"; return 1; }
    done
}

# adversary_kpi_runs_when_image_skipped: the kpi job runs on a green ui and build and on an image
# job that passed or was skipped (a commit without a Containerfile), and on nothing else.
kpi_if() {
    [ "$(kjob "$1" kpi | sed -n 's/^    if: //p')" = "\${{ !cancelled() && needs.ui.result == 'success' && needs.build.result == 'success' && (needs.image.result == 'success' || needs.image.result == 'skipped') }}" ] ||
        { echo "the kpi job's if is not a green ui and build with an image job that passed or was skipped: $(kjob "$1" kpi | sed -n 's/^    if: //p')"; return 1; }
}

# adversary_kpi_holds_no_publishing_permission: the kpi job, which runs on a pull request, reads
# contents and holds no id-token, packages or attestations scope.
kpi_permissions() {
    kjob "$1" kpi | grep -A1 -x '    permissions:' | grep -Fqx '      contents: read' ||
        { echo "the kpi job has no permissions block of contents: read"; return 1; }
    ! kjob "$1" kpi | grep -v '^ *#' | grep -Eq 'id-token|packages|attestations|write-all' ||
        { echo "the kpi job holds id-token, packages, attestations or write-all"; return 1; }
}

# adversary_kpi_records_each_artefact: the kpi job's record step, on the archives of every build
# matrix row, the two UI bundles and the image sizes, records published_binary_bytes of each row's
# b10x-spindle as extracted from its archive (never the .tar.gz), the UI bundles as directories and
# the two image sizes from their files when the image job ran, and nothing of the image otherwise.
printf '#!%s\n' "$shell" >"$kpi/tools/spindle-kpi"
cat >>"$kpi/tools/spindle-kpi" <<'STUB'
log=${KPI_STUB_LOG:?}
case $1 in
    record)
        {
            printf '%s' "$*"
            case $3 in
                --bytes-of)
                    if [ -f "$4" ]; then printf ' = file %s' "$(cat "$4")"; elif [ -d "$4" ]; then printf ' = dir'; fi
                    ;;
                --from-file) printf ' = %s' "$(cat "$4")" ;;
            esac
            printf '\n'
        } >>"$log"
        ;;
    check)
        printf '%s | baseline %s\n' "$*" "$(cat kpi/baseline/artefact.json 2>/dev/null || echo absent)" >>"$log"
        [ "$3" != "$(cat "$KPI_STUB_FAILS" 2>/dev/null)" ]
        ;;
    *) exit 2 ;;
esac
STUB
chmod 755 "$kpi/tools/spindle-kpi"
kpi_record_run() {
    rm -rf "$kpi/r"
    mkdir -p "$kpi/r/tree/target/debug" "$kpi/r/pack" "$kpi/r/tmp/kpi/dist" "$kpi/r/tmp/kpi/ui-dist" \
        "$kpi/r/tmp/kpi/ui-panel" "$kpi/r/tmp/kpi/image-size"
    cp "$kpi/tools/spindle-kpi" "$kpi/r/tree/target/debug/spindle-kpi"
    krun "$1" kpi "- name: Record the artefact sizes" "$kpi/r/record.sh" ||
        { echo "the kpi job has no step 'Record the artefact sizes' with a run block"; return 1; }
    for k_target in $(kjob "$1" build | sed -n 's/^ *- target: *//p'); do
        k_name=b10x-spindle-0.26.0-$k_target
        mkdir -p "$kpi/r/pack/$k_name"
        printf 'binary of %s\n' "$k_target" >"$kpi/r/pack/$k_name/b10x-spindle"
        printf 'license\n' >"$kpi/r/pack/$k_name/LICENSE"
        tar -C "$kpi/r/pack" -czf "$kpi/r/tmp/kpi/dist/$k_name.tar.gz" "$k_name"
    done
    printf '<html>\n' >"$kpi/r/tmp/kpi/ui-dist/index.html"
    printf '<html>\n' >"$kpi/r/tmp/kpi/ui-panel/panel.html"
    printf '27952603\n' >"$kpi/r/tmp/kpi/image-size/x86_64-unknown-linux-gnu"
    printf '26247391\n' >"$kpi/r/tmp/kpi/image-size/aarch64-unknown-linux-gnu"
    : >"$kpi/r/log"
    (cd "$kpi/r/tree" && KPI_STUB_LOG=$kpi/r/log RUNNER_TEMP=$kpi/r/tmp VERSION=0.26.0 IMAGE_RAN=$2 \
        GITHUB_STEP_SUMMARY=$kpi/r/summary bash "$kpi/r/record.sh" >"$kpi/r/out" 2>&1 </dev/null) ||
        { echo "the record step fails with IMAGE_RAN=$2: $(cat "$kpi/r/out")"; return 1; }
}
kpi_records() {
    kpi_env "$1" || return 1
    ! kjob "$1" kpi | grep -Eq -- '--bytes-of[^#]*\.tar\.gz' || { echo "the kpi job measures an archive with --bytes-of"; return 1; }
    for k_dir in dist ui-dist ui-panel image-size; do
        kjob "$1" kpi | grep -Fqx "          path: \${{ runner.temp }}/kpi/$k_dir" ||
            { echo "the kpi job downloads nothing into \${{ runner.temp }}/kpi/$k_dir"; return 1; }
    done
    kjob "$1" kpi | grep -Fqx '          pattern: image-size-*' || { echo "the kpi job downloads no image size"; return 1; }
    for k_ran in true false; do
        kpi_record_run "$1" "$k_ran" || return 1
        k_want=2
        for k_target in $(kjob "$1" build | sed -n 's/^ *- target: *//p'); do
            k_want=$((k_want + 1))
            grep -Eqx "record artefact\\.release\\.$k_target\\.published_binary_bytes --bytes-of [^ ]*/b10x-spindle = file binary of $k_target" "$kpi/r/log" ||
                { echo "the build matrix target $k_target has no published_binary_bytes record of its archive's b10x-spindle: $(tr '\n' ';' <"$kpi/r/log")"; return 1; }
        done
        grep -Fqx "record artefact.release.ui.dist_bytes --bytes-of $kpi/r/tmp/kpi/ui-dist = dir" "$kpi/r/log" &&
            grep -Fqx "record artefact.release.ui.panel_bytes --bytes-of $kpi/r/tmp/kpi/ui-panel = dir" "$kpi/r/log" ||
            { echo "the UI bundles are not recorded as the two downloaded directories: $(tr '\n' ';' <"$kpi/r/log")"; return 1; }
        if [ "$k_ran" = true ]; then
            k_want=$((k_want + 2))
            grep -Fqx "record artefact.release.image.linux-amd64.bytes --from-file $kpi/r/tmp/kpi/image-size/x86_64-unknown-linux-gnu = 27952603" "$kpi/r/log" &&
                grep -Fqx "record artefact.release.image.linux-arm64.bytes --from-file $kpi/r/tmp/kpi/image-size/aarch64-unknown-linux-gnu = 26247391" "$kpi/r/log" ||
                { echo "the image sizes are not recorded from their files when the image job ran: $(tr '\n' ';' <"$kpi/r/log")"; return 1; }
        fi
        [ "$(grep -c '^record ' "$kpi/r/log")" -eq "$k_want" ] ||
            { echo "with IMAGE_RAN=$k_ran the step records $(grep -c '^record ' "$kpi/r/log") figures, not $k_want: $(tr '\n' ';' <"$kpi/r/log")"; return 1; }
        ! grep -q '\.tar\.gz' "$kpi/r/log" || { echo "a record names an archive: $(tr '\n' ';' <"$kpi/r/log")"; return 1; }
    done
}

# adversary_kpi_image_size_on_every_event: the image job writes its checked image's size and
# uploads it as image-size-<target> on every event, a pull request included.
printf '#!%s\n[ "$*" = "image inspect --format {{.Size}} spindle-check:x86_64-unknown-linux-gnu" ] || exit 2\necho 27952603\n' \
    "$shell" >"$kpi/tools/docker"
chmod 755 "$kpi/tools/docker"
kpi_image_size() {
    kstep "$1" image "- name: Record the checked image's size" >"$kpi/size-step"
    [ -s "$kpi/size-step" ] && ! grep -q '^        if:' "$kpi/size-step" ||
        { echo "the image job has no step 'Record the checked image's size', or it runs only on some events"; return 1; }
    kstep "$1" image "name: image-size-\${{ matrix.target }}" >"$kpi/size-upload"
    [ -s "$kpi/size-upload" ] || { echo "the image job uploads no image-size-<target>"; return 1; }
    ! grep -q '^        if:' "$kpi/size-upload" || { echo "the image job uploads its size only on some events"; return 1; }
    grep -q '^        uses: actions/upload-artifact@' "$kpi/size-upload" &&
        grep -Fqx "          path: \${{ runner.temp }}/size/\${{ matrix.target }}" "$kpi/size-upload" &&
        grep -Fqx '          if-no-files-found: error' "$kpi/size-upload" ||
        { echo "the image-size upload is not the file the size step writes, or passes without it"; return 1; }
    krun "$1" image "- name: Record the checked image's size" "$kpi/size.sh" || { echo "the size step has no run block"; return 1; }
    rm -rf "$kpi/s"
    mkdir -p "$kpi/s"
    (PATH="$kpi/tools:$PATH" RUNNER_TEMP=$kpi/s TARGET=x86_64-unknown-linux-gnu PLATFORM=linux/amd64 \
        CHECKED=spindle-check:x86_64-unknown-linux-gnu GITHUB_STEP_SUMMARY=$kpi/s/summary \
        bash "$kpi/size.sh" >"$kpi/s/out" 2>&1 </dev/null) &&
        [ "$(cat "$kpi/s/size/x86_64-unknown-linux-gnu" 2>/dev/null)" = 27952603 ] ||
        { echo "the size step does not write the checked image's size to \$RUNNER_TEMP/size/<target>: $(cat "$kpi/s/out")"; return 1; }
}

# adversary_kpi_against_the_release_before: the kpi job fetches every tag and compares against the
# release tag before its commit (on a tag run the previous release), never --against none; the
# release figures are checked always, the release-image figures when the image job ran, and a
# violation in either fails the step after both ran.
# adversary_kpi_baseline_from_main: a backfill with baseline_from_main reads
# kpi/baseline/artefact.json of the dispatching commit; any other run reads the tag's own.
kg=$kpi/git
mkdir -p "$kg/kpi/baseline"
kgit() {
    GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 git -C "$kg" -c user.name=adversary \
        -c user.email=adversary@example.invalid -c commit.gpgsign=false -c tag.gpgsign=false "$@" >/dev/null 2>&1
}
kgit init -q -b main
printf 'of 0.42.0\n' >"$kg/kpi/baseline/artefact.json"
kgit add kpi && kgit commit -q -m 0.42.0 && kgit tag -a 0.42.0 -m 0.42.0 && kgit tag -a not-a-release -m other
printf 'of 0.43.0\n' >"$kg/kpi/baseline/artefact.json"
kgit commit -q -a -m 0.43.0 && kgit tag -a 0.43.0 -m 0.43.0
printf 'of main\n' >"$kg/kpi/baseline/artefact.json"
kgit commit -q -a -m main
kpi_main=$(git -C "$kg" rev-parse HEAD)
kgit checkout -q 0.43.0
mkdir -p "$kg/target/debug"
cp "$kpi/tools/spindle-kpi" "$kg/target/debug/spindle-kpi"
# <check.sh> <event> <baseline_from_main> <image ran> [job whose check fails]
kpi_check_run() {
    kgit checkout -q -f 0.43.0
    : >"$kpi/c-log"
    printf '%s\n' "${5:-}" >"$kpi/c-fails"
    (cd "$kg" && KPI_STUB_LOG=$kpi/c-log KPI_STUB_FAILS=$kpi/c-fails GITHUB_EVENT_NAME=$2 GITHUB_SHA=$kpi_main \
        BASELINE_FROM_MAIN=$3 IMAGE_RAN=$4 TAG=0.43.0 COMMIT=x GITHUB_STEP_SUMMARY=$kpi/c-summary \
        bash "$1" >"$kpi/c-out" 2>&1 </dev/null)
}
kpi_check_wants() {
    k_want="check --job release --lane artefact --against 0.42.0 | baseline of $1"
    [ "$2" = false ] || k_want="$k_want
check --job release-image --lane artefact --against 0.42.0 | baseline of $1"
    [ "$(cat "$kpi/c-log")" = "$k_want" ]
}
# A second repository where the tag's HEAD^ is one commit past the release before, as on a real
# tag run: 0.43.0, then a commit of main, then 0.44.0. describe must still answer 0.43.0, never
# a describe name of HEAD^.
kd=$kpi/git-distance
mkdir -p "$kd/kpi/baseline" "$kd/target/debug"
kdgit() {
    GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 git -C "$kd" -c user.name=adversary \
        -c user.email=adversary@example.invalid -c commit.gpgsign=false -c tag.gpgsign=false "$@" >/dev/null 2>&1
}
kdgit init -q -b main
printf 'of 0.43.0\n' >"$kd/kpi/baseline/artefact.json"
kdgit add kpi && kdgit commit -q -m 0.43.0 && kdgit tag -a 0.43.0 -m 0.43.0
printf 'of main\n' >"$kd/kpi/baseline/artefact.json"
kdgit commit -q -a -m main
printf 'of 0.44.0\n' >"$kd/kpi/baseline/artefact.json"
kdgit commit -q -a -m 0.44.0 && kdgit tag -a 0.44.0 -m 0.44.0
cp "$kpi/tools/spindle-kpi" "$kd/target/debug/spindle-kpi"
kpi_against() {
    kpi_env "$1" || return 1
    ! kjob "$1" kpi | grep -q -- '--against none' || { echo "the kpi job checks with --against none"; return 1; }
    kstep "$1" kpi "uses: actions/checkout@" >"$kpi/checkout"
    grep -Fqx '          fetch-depth: 0' "$kpi/checkout" && grep -Fqx '          fetch-tags: true' "$kpi/checkout" &&
        grep -Fqx "          ref: \${{ needs.provenance.outputs.commit }}" "$kpi/checkout" ||
        { echo "the kpi job's checkout is not the built commit with its whole history and tags"; return 1; }
    krun "$1" kpi "- name: Hold the artefact sizes against the baseline" "$kpi/check.sh" ||
        { echo "the kpi job has no step 'Hold the artefact sizes against the baseline' with a run block"; return 1; }
    for k_ran in true false; do
        kpi_check_run "$kpi/check.sh" push false "$k_ran" && kpi_check_wants 0.43.0 "$k_ran" ||
            { echo "a tag run with IMAGE_RAN=$k_ran does not check against 0.42.0: $(tr '\n' ';' <"$kpi/c-log") $(cat "$kpi/c-out")"; return 1; }
    done
    grep -q '0\.42\.0' "$kpi/c-out" || { echo "the step does not name the tag it compares against: $(cat "$kpi/c-out")"; return 1; }
    for k_job in release release-image; do
        ! kpi_check_run "$kpi/check.sh" push false true "$k_job" && kpi_check_wants 0.43.0 true ||
            { echo "a violation of job $k_job does not fail the step after both checks ran: $(tr '\n' ';' <"$kpi/c-log")"; return 1; }
    done
    : >"$kpi/c-log"
    : >"$kpi/c-fails"
    (cd "$kd" && KPI_STUB_LOG=$kpi/c-log KPI_STUB_FAILS=$kpi/c-fails GITHUB_EVENT_NAME=push GITHUB_SHA=x \
        BASELINE_FROM_MAIN=false IMAGE_RAN=false TAG=0.44.0 COMMIT=x GITHUB_STEP_SUMMARY=$kpi/c-summary \
        bash "$kpi/check.sh" >"$kpi/c-out" 2>&1 </dev/null) &&
        [ "$(cat "$kpi/c-log")" = "check --job release --lane artefact --against 0.43.0 | baseline of 0.44.0" ] ||
        { echo "a tag one commit past main's release does not check against 0.43.0: $(tr '\n' ';' <"$kpi/c-log")"; return 1; }
}
kpi_baseline_from_main() {
    kjob "$1" kpi | grep -Fqx "      BASELINE_FROM_MAIN: \${{ github.event_name == 'workflow_dispatch' && inputs.baseline_from_main }}" ||
        { echo "the kpi job does not take BASELINE_FROM_MAIN from a backfill's input alone"; return 1; }
    sed -n '/^  workflow_dispatch:$/,/^  [a-z]/p' "$1" | awk '/^      [a-z]/ { inside = ($0 == "      baseline_from_main:") } inside' >"$kpi/input"
    grep -Fqx '        type: boolean' "$kpi/input" && grep -Fqx '        default: false' "$kpi/input" &&
        grep -Fqx '        required: false' "$kpi/input" ||
        { echo "the backfill has no optional boolean input baseline_from_main, false by default"; return 1; }
    krun "$1" kpi "- name: Hold the artefact sizes against the baseline" "$kpi/check.sh" ||
        { echo "the kpi job has no step 'Hold the artefact sizes against the baseline' with a run block"; return 1; }
    kpi_check_run "$kpi/check.sh" workflow_dispatch true true && kpi_check_wants main true ||
        { echo "a backfill with baseline_from_main does not hold against main's baseline: $(tr '\n' ';' <"$kpi/c-log") $(cat "$kpi/c-out")"; return 1; }
    for k_run in "workflow_dispatch false" "push true" "pull_request true" "push false"; do
        kpi_check_run "$kpi/check.sh" ${k_run% *} ${k_run#* } true && kpi_check_wants 0.43.0 true ||
            { echo "a run of ${k_run% *} with BASELINE_FROM_MAIN=${k_run#* } does not hold against the tag's own baseline: $(tr '\n' ';' <"$kpi/c-log") $(cat "$kpi/c-out")"; return 1; }
    done
}

# adversary_kpi_uploads_measured: the kpi job uploads target/kpi/measured/ as kpi-measured
# whenever the commit has the lane, on every event, before the check, so a red check still leaves
# the measurements to take in.
kpi_uploads_measured() {
    kstep "$1" kpi "name: kpi-measured" >"$kpi/upload"
    [ -s "$kpi/upload" ] || { echo "the kpi job uploads no kpi-measured"; return 1; }
    grep -q '^        uses: actions/upload-artifact@' "$kpi/upload" &&
        grep -Fqx '          path: target/kpi/measured/' "$kpi/upload" &&
        grep -Fqx "        if: $held" "$kpi/upload" ||
        { echo "kpi-measured is not target/kpi/measured/ uploaded whenever the commit has the lane: $(tr '\n' ';' <"$kpi/upload")"; return 1; }
    ksteps "$1" kpi >"$kpi/steps"
    k_upload=$(grep -n '^      - name: Upload the measurements |' "$kpi/steps" | cut -d : -f 1)
    k_check=$(grep -n '^      - name: Hold the artefact sizes against the baseline |' "$kpi/steps" | cut -d : -f 1)
    [ -n "$k_upload" ] && [ -n "$k_check" ] && [ "$k_upload" -lt "$k_check" ] ||
        { echo "the kpi job does not upload its measurements before it checks them"; return 1; }
}

# adversary_kpi_pull_request_paths: a pull request that sets the workspace version or changes the
# artefact baseline runs the workflow, so the release pull request measures what its tag publishes.
kpi_paths() {
    sed -n '/^  pull_request:$/,/^[a-z]/p' "$1" >"$kpi/paths"
    grep -Fqx '      - Cargo.toml' "$kpi/paths" && grep -Fqx '      - kpi/baseline/artefact.json' "$kpi/paths" ||
        { echo "the pull_request paths lack Cargo.toml or kpi/baseline/artefact.json"; return 1; }
}

# adversary_kpi_guard_before_build: the kpi job's first step is its checkout and its second the
# guard (id lane) that tests for crates/spindle-kpi/Cargo.toml and nothing about the baseline;
# every later step, the build of spindle-kpi among them, runs only when the guard found the crate
# (the image-size download also only when the image job ran), so a missing baseline skips nothing.
kpi_guarded() {
    ksteps "$1" kpi >"$kpi/steps"
    case $(sed -n 1p "$kpi/steps") in
        "      - uses: actions/checkout@"*" | none") ;;
        *) echo "the kpi job's first step is not its unconditional checkout: $(sed -n 1p "$kpi/steps")"; return 1 ;;
    esac
    [ "$(sed -n 2p "$kpi/steps")" = "      - name: Whether the commit has the artefact lane | none" ] ||
        { echo "the kpi job's second step is not the unconditional guard: $(sed -n 2p "$kpi/steps")"; return 1; }
    kstep "$1" kpi "- name: Whether the commit has the artefact lane" | grep -Fqx '        id: lane' ||
        { echo "the guard step has no id lane"; return 1; }
    krun "$1" kpi "- name: Whether the commit has the artefact lane" "$kpi/guard.sh" || { echo "the guard has no run block"; return 1; }
    grep -Fq '[ -f crates/spindle-kpi/Cargo.toml ]' "$kpi/guard.sh" && ! grep -Eq 'kpi/baseline|artefact\.json' "$kpi/guard.sh" ||
        { echo "the guard does not test for crates/spindle-kpi/Cargo.toml alone"; return 1; }
    [ "$(sed -n '3,$p' "$kpi/steps" | grep -c '')" -ge 7 ] || { echo "the kpi job has fewer than seven steps after its guard"; return 1; }
    k_odd=$(sed -n '3,$p' "$kpi/steps" | while IFS= read -r k_line; do
        case $k_line in
            *" | $held") ;;
            "      - name: Download the image sizes | \${{ steps.lane.outputs.held == 'true' && needs.image.result == 'success' }}") ;;
            *) printf '%s;' "$k_line" ;;
        esac
    done)
    [ -z "$k_odd" ] || { echo "a step after the guard runs on another condition than the commit having the lane: $k_odd"; return 1; }
    kstep "$1" kpi "- name: Build spindle-kpi" | grep -Fq 'cargo build --locked -p spindle-kpi' ||
        { echo "the kpi job has no step 'Build spindle-kpi'"; return 1; }
    for k_tree in "without without" "with without" "with with"; do
        kpi_guard_run "$kpi/guard.sh" $k_tree || return 1
    done
}
# Runs the guard step in a stub checkout of tag 0.25.0 <with|without> crates/spindle-kpi and
# <with|without> kpi/baseline/artefact.json, with a cargo that records being called.
printf '#!%s\necho "$*" >>"%s"\n' "$shell" "$kpi/cargo-log" >"$kpi/tools/cargo"
chmod 755 "$kpi/tools/cargo"
kpi_guard_run() {
    rm -rf "$kpi/g" "$kpi/cargo-log"
    mkdir -p "$kpi/g/tree"
    if [ "$2" = with ]; then mkdir -p "$kpi/g/tree/crates/spindle-kpi" && : >"$kpi/g/tree/crates/spindle-kpi/Cargo.toml"; fi
    if [ "$3" = with ]; then mkdir -p "$kpi/g/tree/kpi/baseline" && printf '{}\n' >"$kpi/g/tree/kpi/baseline/artefact.json"; fi
    : >"$kpi/g/output"
    : >"$kpi/g/summary"
    k_status=0
    (cd "$kpi/g/tree" && PATH="$kpi/tools:$PATH" TAG=0.25.0 COMMIT=x VERSION=0.25.0 GITHUB_OUTPUT=$kpi/g/output \
        GITHUB_STEP_SUMMARY=$kpi/g/summary bash "$1" >"$kpi/g/out" 2>&1 </dev/null) || k_status=$?
    k_line="kpi: 0.25.0 has no artefact lane (crates/spindle-kpi/Cargo.toml); nothing held"
    [ "$k_status" -eq 0 ] && [ ! -e "$kpi/cargo-log" ] ||
        { echo "the guard with $2 the crate exits $k_status or runs cargo: $(cat "$kpi/g/out")"; return 1; }
    if [ "$2" = without ]; then
        [ "$(cat "$kpi/g/out")" = "$k_line" ] && grep -Fqx "$k_line" "$kpi/g/summary" &&
            [ "$(cat "$kpi/g/output")" = held=false ] ||
            { echo "a backfill of a tag without crates/spindle-kpi does not print '$k_line' and hold nothing: $(cat "$kpi/g/out") / $(cat "$kpi/g/output")"; return 1; }
    else
        [ "$(cat "$kpi/g/output")" = held=true ] && ! grep -q 'nothing held' "$kpi/g/out" ||
            { echo "a commit with crates/spindle-kpi and $3 a baseline is not held: $(cat "$kpi/g/out") / $(cat "$kpi/g/output")"; return 1; }
    fi
}

cat >"$kpi/mutant.awk" <<'AWK'
function swap(s, from, to,    i) {
    i = index(s, from)
    return i ? substr(s, 1, i - 1) to substr(s, i + length(from)) : s
}
/^  [a-z][a-z0-9_-]*:$/ { jn = substr($1, 1, length($1) - 1); step = "" }
/^[^ ]/ { jn = ""; step = "" }
/^      - / { step = $0 }
# The upload step of kpi-measured, moved behind the check.
kind == "measured-after-check" && moving && (/^      - / || /^  [a-z]/) { moving = 0 }
kind == "measured-after-check" && jn == "kpi" && $0 == "      - name: Upload the measurements" { moving = 1 }
kind == "measured-after-check" && moving { moved = moved $0 "\n"; next }
kind == "measured-after-check" && jn != "kpi" && moved != "" && /^  [a-z]/ { printf "%s", moved; moved = "" }
kind == "needs-" jn && /^    needs: / { sub(/, kpi\]$/, "]") }
kind == "if-" jn && /^    if: / { $0 = swap($0, " && needs.kpi.result == 'success' }}", " }}") }
kind == "if-sign-skipped" && jn == "sign" && /^    if: / { $0 = swap($0, "needs.kpi.result == 'success' }}", "(needs.kpi.result == 'success' || needs.kpi.result == 'skipped') }}") }
index(kind, "kpi-drops-") == 1 && jn == "kpi" && /^    needs: / { $0 = swap($0, ", " substr(kind, 11), "") }
kind == "kpi-if-no-skipped" && jn == "kpi" && /^    if: / { $0 = swap($0, " || needs.image.result == 'skipped'", "") }
kind == "kpi-if-no-status" && jn == "kpi" && /^    if: / { $0 = swap($0, "!cancelled() && ", "") }
kind == "kpi-id-token" && jn == "kpi" && $0 == "      contents: read" { print; $0 = "      id-token: write" }
kind == "kpi-packages" && jn == "kpi" && $0 == "      contents: read" { print; $0 = "      packages: read" }
kind == "kpi-write-all" && jn == "kpi" && $0 == "    permissions:" { $0 = "    permissions: write-all" }
kind == "kpi-target-dropped" && jn == "kpi" && /^          targets="/ { $0 = swap($0, " x86_64-apple-darwin\"", "\"") }
kind == "build-row-added" && jn == "build" && $0 == "        include:" { print; print "          - target: riscv64gc-unknown-linux-gnu"; $0 = "            os: ubuntu-24.04" }
kind == "archive-measured" && jn == "kpi" { $0 = swap($0, "--bytes-of \"$RUNNER_TEMP/kpi/bin/${name}/b10x-spindle\"", "--bytes-of \"$RUNNER_TEMP/kpi/dist/${name}.tar.gz\"") }
kind == "image-record-off-pr" && jn == "kpi" { $0 = swap($0, "if [ \"$IMAGE_RAN\" = true ]; then", "if [ \"$GITHUB_EVENT_NAME\" = push ]; then") }
kind == "size-step-if" && jn == "image" && $0 == "      - name: Record the checked image's size" { print; $0 = "        if: ${{ github.event_name != 'pull_request' }}" }
kind == "size-upload-if" && jn == "image" && $0 == "      - name: Upload the checked image's size" { print; $0 = "        if: ${{ github.event_name != 'pull_request' }}" }
kind == "size-upload-dropped" && jn == "image" { $0 = swap($0, "name: image-size-${{ matrix.target }}", "name: image-bytes-${{ matrix.target }}") }
kind == "against-none" && jn == "kpi" { $0 = swap($0, "--against \"$against\"", "--against none") }
kind == "against-head" && jn == "kpi" { $0 = swap($0, " HEAD^)", " HEAD)") }
kind == "no-fetch-tags" && jn == "kpi" && $0 == "          fetch-tags: true" { next }
kind == "shallow" && jn == "kpi" && $0 == "          fetch-depth: 0" { $0 = "          fetch-depth: 1" }
kind == "measured-dropped" && jn == "kpi" { $0 = swap($0, "name: kpi-measured", "name: kpi-sizes") }
kind == "measured-if-event" && jn == "kpi" && step == "      - name: Upload the measurements" && /^        if: / { $0 = swap($0, " }}", " && github.event_name != 'pull_request' }}") }
kind == "paths-cargo" && jn == "pull_request" && $0 == "      - Cargo.toml" { next }
kind == "paths-baseline" && jn == "pull_request" && $0 == "      - kpi/baseline/artefact.json" { next }
kind == "build-unguarded" && jn == "kpi" && step == "      - name: Build spindle-kpi" && /^        if: / { next }
kind == "guard-test-changed" && jn == "kpi" { $0 = swap($0, "[ -f crates/spindle-kpi/Cargo.toml ]", "[ -f Cargo.toml ]") }
kind == "guard-baseline" && jn == "kpi" { $0 = swap($0, "if [ -f crates/spindle-kpi/Cargo.toml ]; then", "if [ -f crates/spindle-kpi/Cargo.toml ] && [ -f kpi/baseline/artefact.json ]; then") }
kind == "guard-prints-other" && jn == "kpi" { $0 = swap($0, "has no artefact lane", "holds no artefact lane") }
kind == "record-if-baseline" && jn == "kpi" && step == "      - name: Record the artefact sizes" && /^        if: / { $0 = swap($0, " }}", " && hashFiles('kpi/baseline/artefact.json') != '' }}") }
kind == "from-main-always" && jn == "kpi" { $0 = swap($0, "if [ \"$GITHUB_EVENT_NAME\" = workflow_dispatch ] && [ \"$BASELINE_FROM_MAIN\" = true ]; then", "if true; then") }
kind == "from-main-never" && jn == "kpi" { $0 = swap($0, "if [ \"$GITHUB_EVENT_NAME\" = workflow_dispatch ] && [ \"$BASELINE_FROM_MAIN\" = true ]; then", "if false; then") }
kind == "from-main-input-only" && jn == "kpi" { $0 = swap($0, "if [ \"$GITHUB_EVENT_NAME\" = workflow_dispatch ] && [ \"$BASELINE_FROM_MAIN\" = true ]; then", "if [ \"$BASELINE_FROM_MAIN\" = true ]; then") }
kind == "from-main-env" && jn == "kpi" { $0 = swap($0, "inputs.baseline_from_main }}", "inputs.baseline_from_main || true }}") }
kind == "input-default-true" && jn == "workflow_dispatch" && $0 == "        default: false" { $0 = "        default: true" }
kind == "against-at-distance" && jn == "kpi" { $0 = swap($0, "git describe --tags --abbrev=0 --match", "git describe --tags --match") }
kind == "image-ran-always" && jn == "kpi" { $0 = swap($0, "IMAGE_RAN: ${{ needs.image.result == 'success' }}", "IMAGE_RAN: true") }
kind == "version-of-tag" && jn == "kpi" { $0 = swap($0, "VERSION: ${{ needs.provenance.outputs.version }}", "VERSION: ${{ needs.provenance.outputs.tag }}") }
kind == "env-added" && jn == "kpi" && $0 == "    env:" { print; $0 = "      KPI_AGAINST: none" }
kind == "job-continue-on-error" && jn == "kpi" && $0 == "    timeout-minutes: 30" { print; $0 = "    continue-on-error: ${{ github.event_name == 'pull_request' }}" }
index(kind, "step-continue-on-error:") == 1 && jn == "kpi" && $0 == "      - name: " substr(kind, 24) { print; $0 = "        continue-on-error: true" }
{ print }
AWK

for k_pred in kpi_gates_publication kpi_needs kpi_if kpi_permissions kpi_records kpi_image_size kpi_against \
    kpi_baseline_from_main kpi_uploads_measured kpi_paths kpi_guarded; do
    cases=$((cases + 1))
    why=$("$k_pred" "$workflow") || fail "adversary_$k_pred: release.yml: $why"
done
for k_item in kpi_gates_publication:needs-image-push kpi_gates_publication:needs-image-manifest \
    kpi_gates_publication:needs-sign kpi_gates_publication:needs-publish kpi_gates_publication:if-image-push \
    kpi_gates_publication:if-image-manifest kpi_gates_publication:if-sign kpi_gates_publication:if-publish \
    kpi_gates_publication:if-sign-skipped kpi_needs:kpi-drops-ui kpi_needs:kpi-drops-build kpi_needs:kpi-drops-image \
    kpi_if:kpi-if-no-skipped kpi_if:kpi-if-no-status kpi_permissions:kpi-id-token kpi_permissions:kpi-packages \
    kpi_permissions:kpi-write-all kpi_records:kpi-target-dropped kpi_records:build-row-added \
    kpi_records:archive-measured kpi_records:image-record-off-pr kpi_image_size:size-step-if \
    kpi_image_size:size-upload-if kpi_image_size:size-upload-dropped kpi_against:against-none \
    kpi_against:against-head kpi_against:no-fetch-tags kpi_against:shallow kpi_uploads_measured:measured-dropped \
    kpi_uploads_measured:measured-if-event kpi_uploads_measured:measured-after-check kpi_paths:paths-cargo \
    kpi_paths:paths-baseline kpi_guarded:build-unguarded kpi_guarded:guard-test-changed kpi_guarded:guard-baseline \
    kpi_guarded:guard-prints-other kpi_guarded:record-if-baseline kpi_baseline_from_main:from-main-always \
    kpi_baseline_from_main:from-main-never kpi_baseline_from_main:from-main-input-only \
    kpi_baseline_from_main:from-main-env kpi_baseline_from_main:input-default-true \
    kpi_records:image-ran-always kpi_records:version-of-tag kpi_against:env-added \
    kpi_gates_publication:job-continue-on-error \
    "kpi_gates_publication:step-continue-on-error:Whether the commit has the artefact lane" \
    "kpi_gates_publication:step-continue-on-error:Build spindle-kpi" \
    "kpi_gates_publication:step-continue-on-error:Download the archives" \
    "kpi_gates_publication:step-continue-on-error:Record the artefact sizes" \
    "kpi_gates_publication:step-continue-on-error:Upload the measurements" \
    "kpi_gates_publication:step-continue-on-error:Hold the artefact sizes against the baseline" \
    kpi_against:against-at-distance; do
    k_pred=${k_item%%:*}
    k_kind=${k_item#*:}
    awk -v kind="$k_kind" -f "$kpi/mutant.awk" "$workflow" >"$kpi/m-$k_kind.yml"
    cases=$((cases + 1))
    if cmp -s "$workflow" "$kpi/m-$k_kind.yml"; then
        fail "adversary_$k_pred: the copy '$k_kind' is release.yml unchanged"
    elif "$k_pred" "$kpi/m-$k_kind.yml" >/dev/null; then
        fail "adversary_$k_pred: a copy of release.yml with '$k_kind' passes"
    fi
done

# --- wave 50 U4 adversary, round 1 ------------------------------------------------------------
# Each copy breaks one promise of the kpi job and must be refused by at least one kpi_* predicate.
# adversary_w50_u4_r1_image_ran_not_success: IMAGE_RAN is not the image job's success, so a tag
#   run whose image ran records and checks no image size (acceptance: the nine sizes are held).
# adversary_w50_u4_r1_describe_keeps_distance: `git describe` without --abbrev=0 answers
#   <tag>-<n>-g<hash> whenever HEAD^ is past the previous release, as on every real tag run, and
#   --against then names HEAD^ (git resolves a describe name), not the release before (D3).
# adversary_w50_u4_r1_kpi_job_continue_on_error: a kpi job that may fail reports success to
#   needs.kpi.result, so image-push, image-manifest, sign and publish run on a red check.
# adversary_w50_u4_r1_check_step_continue_on_error: the same for the check step alone.
cat >"$kpi/r1-mutant.awk" <<'AWK'
function swap(s, from, to,    i) {
    i = index(s, from)
    return i ? substr(s, 1, i - 1) to substr(s, i + length(from)) : s
}
/^  [a-z][a-z0-9_-]*:$/ { jn = substr($1, 1, length($1) - 1) }
/^[^ ]/ { jn = "" }
kind == "image-ran-not-success" && jn == "kpi" { $0 = swap($0, "IMAGE_RAN: ${{ needs.image.result == 'success' }}", "IMAGE_RAN: ${{ needs.image.result == 'skipped' }}") }
kind == "describe-keeps-distance" && jn == "kpi" { $0 = swap($0, "git describe --tags --abbrev=0 --match", "git describe --tags --match") }
kind == "kpi-job-continue-on-error" && jn == "kpi" && $0 == "    runs-on: ubuntu-24.04" { print; $0 = "    continue-on-error: true" }
kind == "check-step-continue-on-error" && jn == "kpi" && $0 == "      - name: Hold the artefact sizes against the baseline" { print; $0 = "        continue-on-error: true" }
{ print }
AWK
# HEAD^ is one commit past the release before here, as on a real tag run: 0.44.0 is cut
# from a main that moved on after 0.43.0.
kgit checkout -q -f main
printf 'of 0.44.0\n' >"$kg/kpi/baseline/artefact.json"
kgit commit -q -a -m 0.44.0 && kgit tag -a 0.44.0 -m 0.44.0
kgit checkout -q -f 0.43.0
kpi_r1_distance() {
    krun "$1" kpi "- name: Hold the artefact sizes against the baseline" "$kpi/r1-check.sh" ||
        { echo "no check step"; return 1; }
    kgit checkout -q -f 0.44.0
    : >"$kpi/c-log"
    : >"$kpi/c-fails"
    (cd "$kg" && KPI_STUB_LOG=$kpi/c-log KPI_STUB_FAILS=$kpi/c-fails GITHUB_EVENT_NAME=push GITHUB_SHA=$kpi_main \
        BASELINE_FROM_MAIN=false IMAGE_RAN=false TAG=0.44.0 COMMIT=x GITHUB_STEP_SUMMARY=$kpi/c-summary \
        bash "$kpi/r1-check.sh" >"$kpi/c-out" 2>&1 </dev/null)
    k_status=$?
    kgit checkout -q -f 0.43.0
    [ "$k_status" -eq 0 ] && [ "$(cat "$kpi/c-log")" = "check --job release --lane artefact --against 0.43.0 | baseline of 0.44.0" ] ||
        { echo "a tag run two commits past the release before does not check against 0.43.0: $(tr '\n' ';' <"$kpi/c-log")"; return 1; }
}
for k_kind in image-ran-not-success describe-keeps-distance kpi-job-continue-on-error check-step-continue-on-error; do
    k_case=adversary_w50_u4_r1_$(printf '%s' "$k_kind" | tr - _)
    awk -v kind="$k_kind" -f "$kpi/r1-mutant.awk" "$workflow" >"$kpi/r1-$k_kind.yml"
    cases=$((cases + 1))
    if cmp -s "$workflow" "$kpi/r1-$k_kind.yml"; then
        fail "$k_case: the copy '$k_kind' is release.yml unchanged"
        continue
    fi
    k_refused=
    for k_pred in kpi_gates_publication kpi_needs kpi_if kpi_permissions kpi_records kpi_image_size kpi_against \
        kpi_baseline_from_main kpi_uploads_measured kpi_paths kpi_guarded; do
        "$k_pred" "$kpi/r1-$k_kind.yml" >/dev/null || { k_refused=$k_pred; break; }
    done
    [ -n "$k_refused" ] || fail "$k_case: a copy of release.yml with '$k_kind' passes every kpi predicate"
done
# The behaviour the describe mutant breaks, on this tree: green here, red on that copy.
cases=$((cases + 1))
why=$(kpi_r1_distance "$workflow") || fail "adversary_w50_u4_r1_against_release_before_at_distance: release.yml: $why"
cases=$((cases + 1))
if kpi_r1_distance "$kpi/r1-describe-keeps-distance.yml" >/dev/null; then
    fail "adversary_w50_u4_r1_against_release_before_at_distance: the copy 'describe-keeps-distance' passes"
fi

echo "release-linux-binary-adversary: $cases cases, $failures failed"
[ "$failures" -eq 0 ]
