#!/bin/sh
# Invoked from the exact candidate archive, in a network-isolated container.
set -eu
[ "$(uname -sm)" = 'Linux x86_64' ]
rustc --version | grep -E '^rustc 1\.100\.1 '
jobs="$1"
scope="$2"
triple=x86_64-unknown-linux-musl
bin=./target/$triple/debug/wang
out=/evidence
mkdir -p "$out"
export CARGO_BUILD_JOBS="$jobs" CARGO_NET_OFFLINE=true CARGO_INCREMENTAL=0
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_PROFILE_TEST_DEBUG=0
unset WANG_AOT_CC

step() {
    name="$1"
    shift
    printf '==> %s\n' "$name"
    if "$@" >"$out/$name.out" 2>"$out/$name.err"; then
        if [ "$name" != discover ]; then tail -n 5 "$out/$name.out"; fi
    else
        status=$?
        tail -n 35 "$out/$name.out"
        tail -n 70 "$out/$name.err" >&2
        return "$status"
    fi
}

static_elf() {
    file -L "$1" | tee "$2"
    grep -Eq 'ELF 64-bit.*x86-64.*(statically|static-pie) linked' "$2"
    readelf -lW "$1" >"$2.headers"
    if grep -q 'INTERP' "$2.headers"; then
        echo 'A static target must not request a dynamic interpreter' >&2
        return 1
    fi
}

step build cargo build --locked --offline --target "$triple" -p wang-cli --bin wang
static_elf "$bin" "$out/cli-elf.txt"
step format "$bin" format . --check
step smoke-vm "$bin" run examples/Hello.wang
step smoke-build "$bin" build-bin examples/Hello.wang --backend native --no-plugins -o /tmp/wang-ci-hello
app=/tmp/wang-ci-hello/Hello
static_elf "$app" "$out/program-elf.txt"
step smoke-native "$app"
cmp "$out/smoke-vm.out" "$out/smoke-native.out"
test "$(cat "$out/smoke-native.out")" = 'hello wang, total = 10'
if [ "$scope" = Smoke ]; then exit 0; fi
test "$scope" = Stable

step rust cargo test --locked --offline --target "$triple" -p wang-core -p wang-aot -p wang-cli --all-targets
step byte-window-build cc -std=c11 -O2 -Wall -static crates/wang-aot/tests/fixtures/read_window_runtime.c -o /tmp/wang-ci-window
step byte-window-runtime /tmp/wang-ci-window
step discover "$bin" test . --list --json
step vm-serial "$bin" test . --strict -j 1
step vm-parallel "$bin" test . --strict -j "$jobs"
step native "$bin" test . --strict --native -v -j "$jobs"
