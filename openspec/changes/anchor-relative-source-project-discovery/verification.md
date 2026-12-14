# G01/D01: direct file discovery

Windows x64 MSVC, isolated checkout at `307569075809e994a3f9e2ddadb65a4fdf43838e`. The same five inputs failed on the original implementation (0/5) and passed after the fix (5/5). Each compile and integration process was given a separate timeout, waited on and confirmed exited. Temporary test roots were checked after both runs.

```pwsh
$env:WANG_P01_TYPED_ASYNC = $null
cargo test --locked --offline -j 2 -p wang-core --test direct_file_discovery -- direct_file_ --test-threads=1
openspec validate anchor-relative-source-project-discovery --strict
```

| Case | Before | After |
|---|---|---|
| `direct_file_bare_and_nested_paths_keep_the_dependency_and_selected_entry` | The bare entry lost the ancestor's path dependency. | All spellings have the same checked native source fingerprint and VM output 42, not the package default's 999. |
| `direct_file_package_relative_path_does_not_leave_an_empty_root` | The nested relative path left an empty package root. | Root, watch paths and fingerprint match the absolute build. |
| `direct_file_bare_name_obeys_ancestor_module_policy` | The bare file escaped the enclosing module restriction. | Both paths reject Io with E_MODULE_DENIED. |
| `direct_file_bare_name_checks_ancestor_lock` | The bare file missed the unsupported lock version. | Both paths report E_PACKAGE_LOCK. |
| `direct_file_invalid_nearer_manifest_never_falls_back` | The bare file silently received a synthetic project. | Both paths report the damaged nearest manifest; relative diagnostic labels below cwd remain relative. |

The test changes only its own process directory under a mutex and restores it through a drop guard. No remote dependency, CLI subprocess, native code generation, platform sweep or full regression was needed. This evidence concerns invocation spelling within a checkout, not identical cache keys across unrelated checkouts.
