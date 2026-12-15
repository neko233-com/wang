# Optional source-level checked-root stack carrier

This is an inactive private source candidate for the Win64 stack role.
It is not in Cargo, the checked-root producer, the asset manifest, or
any default/shipped build. The existing MASM file and producer are
unchanged. There is no ENTRY replacement, object rewriting, approval,
provisioning, redistribution, or portability claim.

## Source and ABI

The carrier is `scripts/native/checked-root-stack-v1/stack_probe.rs`.
Its only emitter is `global_asm!`; there are no Rust functions, Rust
ABI wrappers, panic handlers, explicit data objects or external assembly
references. It accepts only the Windows x86-64 MSVC target. The
authoritative old source is `crates/wang-aot/src/chkstk.asm`, Git blob
`7680cd91fdd6d078554540594901bf6ca588ae20` (observed raw SHA-256
`C58A91F3FE8C0FC901DB86482A827E9F3EBE6F3602FF179C6CCE11F7BD05BA60`).

- `__chkstk` is the compiler-facing assembly function. The caller
  supplies the pending allocation size in `RAX`; the caller, not the
  helper, subtracts that size from `RSP`.
- `_chkstk` is the second public entry, a distinct label that immediately
  jumps to the same local entry. It does not push a second return address.
- The body pushes and restores `RCX` and `RDX`, leaves `RAX` untouched,
  and restores `RSP` before its ordinary `ret`. The fixed 4 KiB steps,
  actual memory reads and unsigned loop condition are the old body,
  not a C or Rust reimplementation. Other registers are not written.
  This source adds no general exception-unwind or flags-preservation
  promise beyond the old source. See Microsoft's
  [x64 prolog and epilog reference](https://learn.microsoft.com/en-us/cpp/build/prolog-and-epilog).

Source comparison must keep both public names, the single local loop,
the alias jump, and the same instructions/memory operands in order.
The Rust form changes directives, numeric notation and local symbol
spelling only. It does not assert exact compiled encodings, symbol tables,
unwind records or object metadata; those require a real new audit.

## Proposed object-only gate (not run)

Use only the explicitly trusted native x64 MSVC Rust installation; its
observed rustc file version is `1.100.1 (20ddd0171 2026-11-25)`. Independently
pin the exact compiler, driver and target core before review:

| Input | SHA-256 |
| --- | --- |
| Compiler | `F541BDCFB8AA8D620AAEFD9D61EF2766261E8AAC163F63E210935093D72F92D2` |
| Compiler driver | `97C2BE0F85681DBD58492EF46F67EA80C9EB8CEA6BBEF34F94CF707D6F63E4E5` |
| Installed target core | `AF9785251DED335CD8D8857FCB98C6046AFDCF22FC65249BFADCF7AEC8FC2D28` |

These are known local file identities, not proof of a future invocation's
loaded modules or read closure. Independently pin the raw carrier and
exact command, use an explicit offline environment with no wrappers or
flags inherited, and stage the source byte-for-byte under the same
relative name in two distinct neutral, absent roots at different times.
Use the following direct compiler arguments from each neutral root
(substitute only its own explicitly reviewed prefix):

```text
<pinned-rustc> --edition=2021 --crate-name wang_checked_root_stack_v1
  --crate-type=lib --target x86_64-pc-windows-msvc
  -C panic=abort -C debuginfo=0 -C codegen-units=1
  --remap-path-prefix <neutral-root>=. --emit=obj=stack.obj stack_probe.rs
```

This is object emission only; there is no Cargo, external assembler,
linker, runtime load, dependency download, install or approval step.
Run exactly one owned, pre-enrolled compiler Job at a time, at most
60 seconds each, with both streams captured, natural process-tree
drain and no retry. Start B only after A produced and authenticated
the sole promised object. Save inputs/role facts and raw digests
privately; never copy candidate bytes into an ordinary asset directory.

Inspect both unmodified raw objects: standard AMD64 COFF, two unique
external code definitions at the expected separate addresses and no
runtime imports or relocations, instruction/operand parity, expected
section/directive/unwind constraints, no unknown path-capable structure
and no native host-path indicators. Require complete raw byte identity,
not just matching code or timestamps. The installed compiler can express
the source using [Rust module assembly](https://doc.rust-lang.org/reference/inline-assembly.html)
and supports [object emission and prefix remapping](https://doc.rust-lang.org/rustc/command-line-arguments.html),
but path remapping is best effort. No flag is an absence proof, no scanner
miss certifies privacy, and no COFF bytes should be stripped or normalized.

If object-only evidence passes, a later independent Job may link a
guarded Win64 caller with a known reserve and a separately verified
smaller initial commitment. For each public entry, prove that a stack
request crossed the original guard. Observe the caller's
allocation, preservation of the specified registers/stack, restored
return, and normal exit within a finite Job. Do not rely on a shallow
frame or a precommitted stack to prove guard-page probing. This later
oracle is not part of the proposed object-only gate and cannot approve
ENTRY, a combined pair, or distribution.
