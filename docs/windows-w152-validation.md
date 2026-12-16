# W152: checked Boolean Join, Queue parity, Win64 FFI, and opt-in Tasks

The three default Rust directions used one scoped offline Cargo build on
`6549a79dce5d71a94fffda157da75a9fa6d14d5a`. The corrected compile completed
in 41.964 s. The first actual three-root test wave overlapped for 39.085 ms:
Boolean Join and ordinary VM Queue passed. The original FFI fixture failed
before reaching the intended check, because the authored program used
unsupported type-as-function syntax. Only the authored FFI fixture changed
after that wave; one FFI-only compilation (4.502 s) and its corrected exact
VM test then passed. The corrected test reached `E_FFI_VM_ABI` before
binding, with the DLL deliberately absent. The successful Join and Queue
cases were not replayed.

- **Boolean Join:** ordinary checked `!` and Boolean equality retain evaluation
  order. Actual pending operands, including values returned by an in-process
  Rust host, enter the same bounded view check before a reached Join.
- **Queue:** empty `Pop`, `Dequeue`, and `Peek` use the checked failure path,
  distinct from real zero/false. VM and native checks cover a single receiver
  evaluation, FIFO wrap/growth, and no later operand after an empty read.
- **Win64 FFI:** an independently compiled local C DLL proves all eight mixed
  register/stack argument slots plus signed i8 and float32 returns. It is the
  single held DLL used by the native test; no unrelated names or DLLs were
  selected. The ordinary VM retains explicit refusal for this ABI shape.

One physical shared start ran four distinct source-free Win64 images with
a one-process kernel limit per Job. All four passed with 30.851 ms of actual
overlap (329 ms controller), exact output and exit code, physical dual EOF,
and natural zero active processes:

| Native source-free case | PID | Result |
| --- | ---: | --- |
| Mixed-width typed FFI | 114780 | rc0, exact success marker |
| FIFO with present zero/false | 76612 | rc0, exact receiver and FIFO output |
| Empty Dequeue | 99992 | expected rc1, exact pop diagnostic, no continuation |
| Empty Peek | 31332 | expected rc1, exact peek diagnostic, no continuation |

The normal AOT linker was used for the Queue trio and the FFI image, with
no new stock CLI or runtime-object build. The previous Queue COFF/PEs and
the independent C DLL were reused by verified byte-identical inputs after
the fixture-only FFI edit. No test that passed was rerun.

The Win64 managed Task carrier remains **off by default**, hidden
Rust entrypoint for checked fresh source only, with at most two owned
workers. A separate feature-only Core compile passed; one exact serial
libtest reported all three passing (cross-worker alias handoff,
cancellation/erased-authority refusal, and release on queue refusal),
exit 0, empty stderr, dual EOF, and natural zero active processes.
Because the opt-in can add a Rust enum variant through feature unification,
Rust enum layout and exhaustive pattern matching are not compatibility
promises for opt-in builds. The C ABI keeps its existing Unsupported tag.
Its stricter one-process wrapper did not seal: the Job's cumulative
counter was two and no second identity was observed. This is a real passing
test report with an unresolved process-accounting receipt, not proof that
no additional process ever ran. Unchanged tests were not replayed.
A separate Cargo check confirmed that C Embed type-checks with the managed
Core feature unified. It did not link or run an SDK binary. Receipt
`73DAEF4AD16562CC994CC3E7D96904F92767841B8D1CCF0D98FC9F5B3C0EB5F5`.

The original default build's typed PE flag assertion failure and the
first FFI VM test's source-syntax failure remain in their original receipts.
This is targeted Wang verification, not Windows sign-off, package
installation, or evidence for other platforms.

Evidence SHA-256: default compile
`F00F8BBF24CF383C5D7FD046A7516FDAEA27A94ED1D710C9855013B0ADAB3830`;
initial three-root matrix `4E2C2DD6D7910A543BD00F14B53106593F882F3C6B967379E72154BD717FB57B`;
corrected FFI VM `546F470194C62A5671342F3EFFF1069676AFC715986E0F74EB14DC3F839A61CB`;
managed raw Job `056A47C22D1D536CEC8C8B87286C7C0EC062E2F9284B8966F4B2949FA6880F21`;
Queue link `DB28000470A7415134547C1FC5D16FD03BBABA25731272BDC471FE98B97EEC0C`;
FFI link `83DEBF85863980E691BD7A848CE7C853A5612A2BD23ED9FBF4FADE700FF61057`;
native four `3C8E0EA957B26154CAF3951BC4E7E1DD5E676112CF63CB5C8AA9EF0414CC56AA`;
strict Boolean scope `696F3250BDBA155856375DBEC485CC1C8F2C52D824C20E8884A58BF6621FAFC2`.
