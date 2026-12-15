# Focused Windows gate (pending)

Keep the existing compiler and runtime object policy. Use one freshly built default CLI from the exact combined checker sources and their three unchanged companion objects plus canonical Types. Do not build or run earlier binaries. No explicit syntax migration is required for valid users; split a no-result call into a standalone statement, then supply a real value or an explicitly supported Option.

## Checker and reference VM

```text
cargo test --locked --offline -j 2 -p wang-core --test f2_void_value_slots -- --test-threads=1
```

The integration target checks eight type slots, eighteen erased/array cases and five allocation or mapping refusals at exact byte spans. It also checks incomplete paths (one-sided branch, possibly empty while, zero-trip range and partial class), exhaustive matching, Option payload and context refusals, and rejection of three explicit or non-tail script values. None of the rejected sources may run. Positive controls cover valid interfaces and erased parameters, actual dynamic integer/array round trips in the source VM, the script echo path and the fixture. A passing checker group alone is not native evidence.

## Exact application path

Use the same CLI for all steps. Run from isolated directories with a separate initially empty WANG_HOME. Copy the checked-in fixture without edits as `main.wang` for application packaging; keep the original name for file tests. Launch each actual image already enrolled in a bounded owned Job, collect exact stdout, stderr, exit and cleanup.

```text
wang test tests/f2-void-value-slots.test.wang --strict -j 1
wang test tests/f2-void-value-slots.test.wang --native --strict -j 1
wang script -e 'Io.Println("hello")'
wang run main.wang
wang build-lib main.wang -o slots.wanglib
wang build main.wang --no-plugins -o native
wang run slots.wanglib
<verified native image>
wang format tests/f2-void-value-slots.test.wang --check
openspec validate reject-void-value-slots --strict
openspec validate type-system-generics --type spec --strict
```

Require three tests per mode; the script prints exactly `hello` plus LF. For cold execution, remove the copied source from the runnable tree after packaging and use a clean directory containing only the archive and a fresh home. Require a normal wanglib/1 ABI 2 archive with only its entry module, no plugins, a separate self-linked AMD64 PE, and identical exit zero with UTF-8 `value slots passed` plus LF on source, cold and native. The fixture passes actual dynamic scalar and sequence arguments and checks the call count; dynamic downcasts in the separate Rust control are VM-only.

No claim of general Optional layout, dynamic dispatch proofs, all pre-existing builtin forms, cross-target support or a complete nullability sign-off.
