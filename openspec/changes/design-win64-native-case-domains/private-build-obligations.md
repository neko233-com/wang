# W3b.3 · Win64 linked-case build obligation

Source only. No build, runtime probe, wire I/O or PE execution is recorded
here. Base `1942a3d6875f7db719cf3c778a4a2ad48f402766` differs from
`e800c0143cdb7a98129b41d69ad2346c8c8c0882` only in documentation. The
independent CLI test contract is `private-case-wire.md` at
`8d66d54619e7eb0c445765453275c1fa2828f2c6`, not a compiled dependency.

## Available before emission

Only the x64 Windows MSVC AOT **test** module
`linker::receipt_manifest` owns `PendingImage`. It owns the actual private
`AotCompiler::linked_case_image` constructed from the complete
`select_tests(p, None)`. The CaseV2 constructor rechecks that ordered list,
the closed root graph and supported calling roles. The draft checks the
declared, distinct, zero-argument, zero-result root IDs in the order
`emit_test_main` uses. IDs are compiler-local; do not persist or transfer
them. No selection, ordinal or digest in this draft comes from runtime text.

- Requested profile: receipt 1, Case ABI 2. An opaque nonzero entry label
  is a request, not proof of an emitted table. The run identity belongs
  to a future launcher, **not** the build. Neither identity is a credential.
- Probe only: one checked module, no pruning or manifest policy. SHA-256
  covers the actual UTF-8 source bytes, without newline normalization.
- N must be 1..4096. SHA-256 starts with ASCII
  `wang/native-test/ordered-selection/v1` (no terminator). For each
  qualified key then display name, hash the u64 little-endian byte length
  followed by the exact UTF-8 bytes. No sorting after selection.
- The compiler presently has the CaseV2 begin/run hooks, **not** the
  checked receipt emitter. There is no conversion from this draft to an
  accepted build, launch permission, decoded event or settlement.

## Required before a paired launch (not implemented)

1. **Emitter binding.** In the same compiler, bind the requested entry,
   versions, N and digest to a unique private entry and a read-only table
   of the ordered resolved function targets. Check the generated code's
   call edges and relocations to those exact roots, not merely matching
   symbol text. The entry must require the matching private writer and
   terminal finalizer. Ordinary, Hosted, filtered and stale images are not
   eligible. No fallback to another constructor.
2. **Build seal.** Record the compiler and source identities, target and
   private settings. Bind the exact input byte lengths and SHA-256 per
   role, in link order: generated code, matching freestanding CaseV2 +
   writer, matching Types, stack. Require the private exports to have
   unique strong definitions and reject missing/mismatched inputs. Link
   once, then pin the resulting PE bytes (length and SHA-256), entry and
   table evidence in an independently held build record. Never embed a
   self-referential PE digest. No such object or image hashes exist here.
3. **Independent launch.** The private owner must verify this build record
   against the exact executable held for creation, derive the same full
   selection from the checked input, and supply a fresh nonzero run per
   launch. No header, environment variable, filename or console output
   supplies the expectation. The two Rust test crates have separate
   `cfg(test)` boundaries. The CLI's ordinary AOT dependency cannot create
   a linked-case test image. No public option or exported helper is needed.
4. **Runtime and consumer.** Before user code, validate a separately
   reviewed one-shot bootstrap and the compiled table. The owner must
   have enrolled this process in its Job before resume. Emit Open only on
   real admission. Preserve the original streams and require full writes
   of the first failure, row, any stop text and private events. Quiet
   requires actual domain retirement, not just a printed row. Do not
   translate a generic admission or deadline string into a known stop:
   the exact typed branch, no integrity/output fault, and the matching
   terminal exit are mandatory. A sole final End, independent root exit,
   clean Job, Active=0 and three complete EOFs are all required. The
   self-child test adapter is not a bootstrap protocol for native code.

## Independent healthy witness

`crates/wang-aot/tests/fixtures/receipt_pair.wang` (253 bytes, LF):
`b48e91068aed2a83315a4c1ce7fb285321afb722ea43c3702f2afaf2758fd651`.
The fixture declares beta before alpha. Alpha uses the existing W5 zero
timer and ordinary finite worker; beta prints exactly `tail` without LF.
The one new Rust test is
`linker::receipt_manifest::win64_receipt_selection_matches_the_two_case_wire_fixture`.
It checks the pre-emission draft only: (m0::alpha, alpha), (m0::beta, beta),
selection digest
`5daeab7465e88e92b42b3ff3e736cf8381149fe0b9eeaf92d1436b4c5ab43135`.

A later, separately authorized healthy paired check would expect 224
control bytes (64 + five 32-byte frames), two Open / Quiet-pass pairs
using actual increasing epochs, then Done(2,2). Expected stdout bytes:
`\x1ewang-test/1\ntest alpha ... ok\ntail\x1ewang-test/1\ntest beta ... ok\n`.
Expected stderr empty, natural exit 0. The example epochs in the CLI byte
fixture are not runtime expectations. This cannot prove Stop or Hosted.
