#!/usr/bin/env bash
# AOT consistency gate: build seven baseline samples and compare native output
# with the interpreter. Deterministic samples must match byte-for-byte; logging
# ignores ISO timestamps; coroutine compares per-worker event sets.
set -euo pipefail

cli="${1:-./target/release/wang}"
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$root"

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT

for sample in hello class tour gc interface logging; do
  echo "== $sample =="
  "$cli" run "examples/$sample.wang" > "$tmp/$sample.interp"
  "$cli" build "examples/$sample.wang" --target native -o "$tmp/dist-$sample" >/dev/null
  bin="$(find "$tmp/dist-$sample" -maxdepth 2 -type f -perm -u+x | head -n1)"
  if [ -z "$bin" ]; then
    echo "::error::no executable AOT binary for $sample"
    exit 1
  fi
  "$bin" > "$tmp/$sample.aot"
  if [ "$sample" = "logging" ]; then
    sed -E 's/^[0-9]{4}-[0-9]{2}-[0-9]{2}T[^ ]+ //' "$tmp/$sample.interp" > "$tmp/$sample.interp.norm"
    sed -E 's/^[0-9]{4}-[0-9]{2}-[0-9]{2}T[^ ]+ //' "$tmp/$sample.aot" > "$tmp/$sample.aot.norm"
    diff -u "$tmp/$sample.interp.norm" "$tmp/$sample.aot.norm"
  else
    diff -u "$tmp/$sample.interp" "$tmp/$sample.aot"
  fi
done

echo "== coroutine =="
"$cli" run examples/coroutine.wang > "$tmp/coroutine.interp"
"$cli" build examples/coroutine.wang --target native -o "$tmp/dist-coroutine" >/dev/null
bin="$(find "$tmp/dist-coroutine" -maxdepth 2 -type f -perm -u+x | head -n1)"
if [ -z "$bin" ]; then
  echo "::error::no executable AOT binary for coroutine"
  exit 1
fi
"$bin" > "$tmp/coroutine.aot"
grep -q 'worker 1 done' "$tmp/coroutine.aot"
grep -q 'worker 2 done' "$tmp/coroutine.aot"
grep -q 'main end' "$tmp/coroutine.aot"
sort "$tmp/coroutine.interp" > "$tmp/coroutine.interp.sorted"
sort "$tmp/coroutine.aot" > "$tmp/coroutine.aot.sorted"
diff -u "$tmp/coroutine.interp.sorted" "$tmp/coroutine.aot.sorted"
echo "AOT consistency: 7 samples passed"
