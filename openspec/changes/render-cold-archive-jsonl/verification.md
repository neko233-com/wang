# Focused Windows plan and measured result

~~~powershell
cargo test --locked --offline -j 2 -p wang-cli --test cold_run_jsonl -- --nocapture
openspec validate render-cold-archive-jsonl --strict
openspec validate tooling-lsp --type spec --strict
~~~

This integration target can share a Cargo command and actual CLI with
other selected targets. No second CLI build is required. Use a disposable
local temporary root and an outer bounded Job. The single test uses the
existing strict `windows_job::Image` guard with 20 s per child, no nested
Git opt-in and no network or application hooks.

- Generate one archive and one plugin-free native image in the fixture.
  Require the native retention report and a real AMD64 PE. Copy just the
  new archive into an independent directory; remove the disposable source
  copy before the first cold run. No older package is used.
- Run four selectors on the source VM, new archive, and same native image.
  No argument returns 0; `exit` returns 7. Both print the success line.
  Verify `Err(0)` differs from `Ok(0)` and a missing value differs from
  `Some(0)`. Assert the live count rises by two and is restored on both
  ordinary return paths. Require one observed operand step on the error
  path and a second step only on success.
- `load` fails during global initialization before stdout. `panic` stops
  inside the operand of `Result.Try`, after the visible prefix and before
  continuation. Both exit 1. Check the existing native text separately;
  VM JSONL must preserve the exact call range, the available stack notes,
  and for the cold archive the synthetic path `src/main.wang`.
- Check the unchanged text banner, a nonexistent archive with no invented
  location, and a compile diagnostic in a separate source-only control.
  There are 17 bounded invocations in all (2 packaging, 12 program controls,
  3 extra controls). No raw pointer, old failing program, malformed package
  or watcher is needed.
- This does not prove general cleanup on fatal termination, task
  cancellation, C unwinding, all error categories or other platforms.

## Measured result: Windows x64 MSVC, 2026-12-15

One integration test passed on `57fe06421d15dd05d4796bc3836d3706d7c4caa2`
(tree `6c1b2465e63859a7a858edc31b380f1f205e61a5`). Runtime/product
code, Wang input and CLI are identical to the first attempt.

### Why the first attempt stopped

On `922246a7da040ab693b3ecbcb8468b9b90c99672`, the locked, offline
two-job Cargo invocation with both `cold_run_jsonl` and
`scalar_float_order` compiled the CLI and both tests. Packaging, default
execution and status 7 on source and native passed. The source VM `load`
diagnostic then failed the **test's** end-column assertion (41 vs 40).
Cargo returned 101, before running the float test. No cold-archive program
execution was counted from that attempt.

For an expression statement, `parser.rs::parse_expr_statement` joins the
expression to its semicolon. `eval_call` passes that span to `Panic`;
`Diagnostic::json_line` converts its exclusive end. The LF fixture's two
complete statements cover UTF-8 bytes [245, 277) and [415, 440). The first
starts at 8:9, with `)` at column 39 and `;` at 40, so its end is 8:41.
The second runs from 16:9 to 16:34. The only edit was including the literal
semicolon in the test's source anchor. No numeric allowance was added.
The original temporary project was already dropped, so the corrected
cold test packaged a fresh input. No other passed test was rerun.

### Measured cases

Only `--test cold_run_jsonl` was selected on the follow-up Cargo run,
again locked and offline, `-j 2 --message-format=json-render-diagnostics`
and `--nocapture --test-threads=1`. Cargo reported `fresh=true` for the
identical CLI, `fresh=false` for the rebuilt cold test. Both tests' dep-info
bound the same CLI. The [float test](../check-scalar-float-order/verification.md)
ran separately from its originally compiled executable, exactly once.

All 17 guarded invocations passed: two packaging steps, the following
four cases on source VM, standalone cold archive VM and one plugin-free
self-linked AMD64 PE, and three controls. The two packaging attempts
produced identical archive, pack and image hashes.

| Selector | Exit on each route | Exact stdout (LF escaped) | stderr |
| --- | ---: | --- | --- |
| no argument | 0 | `values and owners intact\n` | empty |
| `exit` | 7 | `values and owners intact\n` | empty |
| `load` | 1 | empty | initialization diagnostic |
| `panic` | 1 | `values and owners intact\nbefore operand\n` | operand diagnostic |

Source and archive errors were single nine-field JSONL error records with
the statement spans above and notes for `initialize` or
`operand → through → main`. The source path was absolute, the cold path
`src/main.wang`. The native image emitted exactly
`wang: archive initialization\n` or `wang: archive operand\n`, not JSON.
The text-mode archive control kept the banner and normal result. A missing
archive produced one error with all five location fields null; the invalid
source control reported line 1. Both exited 1 without stdout. The fixture
also checked the recoverable values, trace 1 versus 12, and two nested Arc
owners restored on ordinary return. It does not test recovery from fatal
termination, other platforms, Hosted, watch mode or the full error model.

### Provenance

Both Cargo runs used a pre-enrolled, bounded local Job with no other Cargo
root observed at admission. First PID 90244 (27,781 ms), then PID 108448
(2,213 ms). Each had both streams at EOF and zero active members without
forced cleanup. Scoped strict change/spec checks passed (PIDs 43380 and
51344, empty stderr); all Jobs drained by EOF. Child processes used the
fixture's own 20 s Job limit. The first failure's full Cargo streams and
hashes of captured command streams were retained, not raw copies of
temporary projects or every child diagnostic.

SHA-256:

~~~text
CLI              75F2FB5D6B4D1899CEDABB12D2D82CC46A8FA547F1274959A9F3C81373B3FC9A
first test       937F966764D3D67382A8E41A826034498EA559C98BFD952B78B234152FC0C285
corrected test   4078E93740546EC879803AD2F26C6C64A48F0AF579A1C9A9DA9B048B23933B1E
Wang source      788ADF8B8A1E1D03AD890850830B83487D323E9948736F80D2635E7A53DAFEF4
archive          8CA96867CC8CC36E11459E754158D87658135EE8C16543FCF46A6600D3C61740
pack             3A52F32A84CDB040C4D9D255A2C24AEBD28498CD05E6A539FE4D1D73E7ABC230
native image     373627D723B18A212E85859690CB9C3A2A0AEEF9CC9059A7DB638076D027117B
first index      6FFD0BE6648AE28DC66978E443BC2E4819147BDA42054C9F4A75F413A874DF5D
verified index   03D2BF1C70B449BB9BBA3BCD9331FC5D35F76EFA61703D4E37552D851C981288
~~~
