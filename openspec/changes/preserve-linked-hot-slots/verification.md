# W53 | Windows VM archive ownership

Tested source: `b3780ab232668d58f054af32250b0d234658a291` (tree `d8fd89810cd57545e43e5c71697b00ec0097cff2`), based on `dafd5d903df8239589a67297b5e4f73e9aeccc4f`. All thirteen source-stage blobs equal the corresponding private `6a7fad50b2bf47e535f8a9704bbf0e10474a94b7` blobs. Only the requirement wording and this change's evidence and checklist changed after the test.

## Focused gate

Foshan Windows x64, 2026-12-15. Fresh isolated target and scratch directories, stable MSVC Rust toolchain, test/dev debug info off, Wang environment overrides absent. One invocation:

```pwsh
cargo test --locked --offline -j 2 -p wang-core --test hot_archive_bindings --message-format=json-render-diagnostics -- --test-threads=1
```

**5 passed, 0 failed, 0 ignored, 0 filtered** in 0.18 s of test time. The three existing dead-code warnings were in `reflection.rs`.

- `reversed_direct_packages_keep_globals_fields_and_enum_owners`: physical path packages encoded to bytes, isolated source directories removed before cold open. Checked the reversal of `pkg0`/`pkg1` and changed local aliases. Per-package counters, one marked class with an integer field and one enum member each yielded `11,12,7 / 81,82,9` followed by `12,14,7 / 82,84,9`.
- `edited_helper_or_extra_root_binding_refuses_then_exact_retry_commits`: a comment-only helper edit during relocation and an additional owner each failed before the candidate marker. Project identity and reload count held; previous counters advanced twice, then a compatible retry committed once.
- `genuine_local_file_can_displace_a_package_and_then_edit_in_place`: the real local file started at its own value. Counters advanced from `11,81` to `12,82,401` and then `13,83,402` with stable in-place bindings.
- `overwritten_local_alias_cannot_authorize_even_a_single_file_move` and `indirect_binding_with_the_same_synthetic_importer_path_is_not_a_proof`: checked virtual link graphs rejected the uncertain swap and retained the callable previous generation.

The latter two cases used the in-memory linked-source checker; the first three exercised the writer and cold reader. The executable was the Rust integration test PE, not a native Wang application or a separate host DLL. No watcher, Git provenance, changed-tree migration, shared-handle payload compatibility or non-Windows claim.

## Receipt

Cargo PID 4876 entered an owned Job before execution, 300 s bound, exited 0 and was waited. The Job still had one unidentified member after the root and grace period; only that Job was stopped and its final active count was zero. No fixture source directory remained. The fresh compiler-artifact JSON identified the test target and source and its dependency sidecar mentioned `hot_archive_bindings.rs`.

| SHA-256 | Item |
| --- | --- |
| `5C06B1DA6B9118D7A0FC97C810322F864132D27A674F9B93E1299F5A252EFE9D` | Test source |
| `57726F9D362D9AA46229B439B9EAE2CF9D07AFA74CE2F650A16B8FBC0C23D35C` | AMD64 test executable |
| `4D5D8BDE2EBEC918CB9FE18FF0ED4744DC5B508EFBCE56DA32D15D44D64895B6` | Test dependency sidecar |
| `19F03205F30F0AE974E80EEA1FBCBB1ABFE9C611F8F4EAE0187F03278EA55375` | Cargo stdout |
| `7ABD806EEA4EAA25827F48F06B8DD5707455F2F2DDBF83F4227CD1A4D782DC96` | Cargo stderr |

The first strict change validation exited 1 solely on the >500-character requirement warning. Shortened both matching requirement paragraphs and moved detail to the scenario. The change retry and first canonical validation each exited 0 with empty stderr. All three validation Jobs were bounded at 20 s, waited and drained naturally to zero. No Cargo rerun.

```pwsh
openspec validate preserve-linked-hot-slots --strict
openspec validate hot-reload-modules --type spec --strict
```
