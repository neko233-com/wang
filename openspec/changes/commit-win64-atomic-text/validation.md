# Focused Windows gate (pending)

Use only the new source. Pin a clean detached source tree on Foshan, the native Git tree ID, the six raw inputs in `crates/wang-aot/build_support/windows_types.inputs` and all four runtime objects. Keep the prior public Types untouched. In a private tree rebuild **only** Types once; confirm its source marker and that FS, sync and log have not changed. A combined build can reuse those exact inputs and Types after a byte comparison. Seal one default Windows x64 CLI and its dependency file. No plugins, opt-ins, earlier executable, network, shared package state, broader suite or other platform.

All commands below are argument lists for a deadline runner, not unbounded shell instructions. Enroll each child in a new kill-on-close Job **before** execution. Use a new, unlinked work directory and private WANG_HOME per route. Keep the existing default filesystem capabilities; no WANG_SANDBOX override. Capture exact command, PID, output streams, exit and hashes and always wait/clean **only that Job** in a finally block. Preserve the first failure, require zero remaining members. Use 120 s for Types, 420 s for the one Cargo build, 30 s for linking and file tests, 20 s for each other child. Keep the scratch results for byte inspection.

## Build and tests

```text
pwsh -NoProfile -File scripts/build-aot-runtime.ps1 -TypesOnly
cargo build --locked --offline -j 2 -p wang-cli
wang test atomic_text_save.test.wang --strict -j 1
wang test atomic_text_save.test.wang --native --strict -j 1
```

Use dev/test debug level 0, an isolated target, no optional feature overrides and at most one other heavy group. Run the two tests on exact copies of [the focused suite](../../../tests/atomic_text_save.test.wang) in scratch directories. Require three tests in each mode, no skips or unsupported cases.

## Caller and independent bytes

Copy [the save fixture](../../../tests/fixtures/atomic-text-save.wang) to an owned scratch directory as `main.wang`.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified PE>
<same PE> occupied
```

Require a plain ABI 2 wanglib/1 with the exact entry, fs and os sources. Move the private input copy out of the source path; the cold directory starts with only the identical archive. Require manifest target bin-aot, self-link receipt and actual AMD64 PE32+; invoke the PE itself in a fresh directory, and the same image with the selector in another. Record artifact and stdout hashes, exit 0 and no application stderr (only the normal install notice on cold load). No caller path may be reused.

- For each of the first three runtime routes require exactly `atomic save: ok` and LF. Independently construct 65,536 bytes of 0x78 followed by `00 e5 ad 98 e6 a1 a3 f0 9f 99 82 0a`. Compare every byte and length (65,548) of `save slots/chapters/slot 1/checkpoint.txt` on disk, never console-decoded text. Only two other files under that root: `checkpoint.txt.tmp-00` is ASCII `neighbor`, and `locked/kept.txt` is ASCII `unchanged`. Check the exact directory set too. No new stage remains.
- The Windows-only exhaustion selector must print exactly `atomic occupied: ok` and LF. It checks the AlreadyExists envelope. The independent inspection must find exactly `occupied/checkpoint.txt` with ASCII `live` and its 16 siblings suffixed `.tmp-0` + each lowercase hex digit. Each contains ASCII `neighbor-` + that digit, no newline. Do not remove or truncate any probe file to test recovery.

## Existing application

From an unchanged private copy of [order_report](../../../examples/order_report/), use the same CLI to run `wang build-bin . --backend=native --no-plugins -o out`. Check the PE and self-link manifest and invoke that image once with `-o "weekly exports/2026/paid report.json" --status=paid orders.yaml`. Start with that destination directory absent. Require exit 0, no stdout or stderr, a single UTF-8 JSON file ending in LF, CNY net `60.17` and two paid orders (0001 and 0003). No other file may appear under `weekly exports`; the input stays byte identical.

```text
wang format tests/atomic_text_save.test.wang --check
wang format tests/fixtures/atomic-text-save.wang --check
openspec validate commit-win64-atomic-text --strict
openspec validate stdlib-fs --type spec --strict
```

Use only the local installed OpenSpec with telemetry/update checks off. These checks are not a fault injector: write, flush, disposition and close failures, crash recovery, concurrent namespace changes, all path encodings and non-Windows backends remain unmeasured.
