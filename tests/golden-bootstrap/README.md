# S5 bootstrap golden corpus

Working definition used by `scripts/bootstrap-gate.ps1` for the S5
self-host milestone. No S5/bootstrap capability spec exists in `agent-rule/specs/` yet,
so this file records the gate's current scope instead of claiming an approved contract.

## What S5 means here

S5 is the self-host (bootstrap) stage: a Wang compiler written in Wang that can be
built by the Rust-hosted compiler and then reproduce the reference observable
behaviour on a fixed corpus. "Observable behaviour" means exit code, stdout and
stderr after normalisation. The gate deliberately does not compare timings or
absolute paths.

Status: `[planned]`. As of 2026-12-10 the repository has no self-hosted
compiler source or binary. The only compiler is the Rust-hosted `target/debug/wang.exe`.
So the default gate reports `SKIP` (exit 2), never a false `PASS`.

## Layout

```text
tests/golden-bootstrap/
  README.md
  cases/<case-name>/
    input.wang | input.test.wang   # source fed to the compiler
    expected.json                 # invocations and expected result
    *.stdout.txt / *.stderr.txt    # exact expected streams
```

`expected.json`:

```json
{
  "description": "why this case exists",
  "input": "input.wang",
  "invocations": [
    {
      "name": "check",
      "args": ["check", "<input>"],
      "exit": 0,
      "stdout": "check.stdout.txt",
      "stderr": null
    }
  ]
}
```

`<input>` is replaced by the absolute path of the case input. `null` means
the stream must be empty; a file name means the stream must match that file.

## Running the gate

```powershell
# S5 self-host gate (SKIP + exit 2 until a self-hosted compiler exists)
.\scripts\bootstrap-gate.ps1

# Validate the golden corpus against the Rust-hosted reference compiler
.\scripts\bootstrap-gate.ps1 -Baseline

# One case only
.\scripts\bootstrap-gate.ps1 -Baseline -Case hello-run

# Treat SKIP as success (not recommended for CI)
.\scripts\bootstrap-gate.ps1 -AllowSkip
```

Self-host compiler lookup order: `-WangBin`, `$env:WANG_SELFHOST_BIN`,
`build/selfhost/wang.exe`, `build/selfhost/wang`.
Baseline lookup order: `-WangBin`, `$env:WANG_BIN`,
`target/debug/wang.exe`, `target/release/wang.exe`.

Exit codes: `0` PASS, `1` FAIL, `2` SKIP (unless `-AllowSkip`).

## Normalisation

Both actual and expected text go through the same rules before comparison:

- CRLF becomes LF; a leading UTF-8 BOM is removed.
- The case directory becomes `<case>` and `<case>\` becomes `<case>/`.
- Test durations `(N ms)` become `(<ms>)`.

Anything else is compared byte for byte. Do not edit an expectation just to make a red
case green; a changed expectation is a language/compiler behaviour change and needs review.

## Corpus

| Case | Invocation | What it pins |
| --- | --- | --- |
| `hello-run` | `run` | minimal program output and exit 0 |
| `check-ok` | `check`, `run` | class/function/call accepted and executed |
| `type-error` | `check` | stable type-mismatch diagnostic, exit 1 |
| `parse-error` | `check` | stable parser diagnostics, exit 1 |
| `runtime-error` | `run` | stable out-of-bounds diagnostic, exit 1 |
| `test-runner` | `test -j 1` | `@test` discovery, summary line, normalised durations |

The corpus is intentionally small. It covers the `run`, `check` and `test`
surfaces that a bootstrap compiler must match first.

## What is still missing

1. An `agent-rule/specs/` capability for self-host/bootstrap with a real S5 contract.
2. Wang sources for the self-hosted compiler (lexer/parser/checker/interpreter at minimum).
3. A build pipeline that produces `build/selfhost/wang.exe`: stage 1 built by the
   Rust compiler, stage 2 built by stage 1.
4. A fixed-point check (stage 2 and stage 3 produce identical observable output).
5. Wider parity once the first stages pass: stdlib imports, AOT, `.wanglib` and hot reload.

Until 1-3 exist, this gate can only report `SKIP` in self-host mode. Baseline mode is the
part that is executable today.
