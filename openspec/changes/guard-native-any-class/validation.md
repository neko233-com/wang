# Focused Windows plan (not measured)

Use one approved clean integrated source, pinned unchanged runtime objects, default settings, one locked offline build and one shared CLI. Run each command under an owned, pre-enrolled bounded Job; require exit 0, both output streams closed and zero active members. Halt on the first mismatch. The refusal matrix is a Rust classification test only, not rejected Wang source, a runtime probe or a negative program execution.

```text
cargo test --locked --offline -j 2 -p wang-aot --lib -- tests::native_any_class_requires_exact_constructor_keys --exact --test-threads=1
wang test examples/tests.test.wang reflect_new_zeroes_fields_and_field_set_writes --strict --jobs 1 --verbose
wang test examples/tests.test.wang reflect_new_zeroes_fields_and_field_set_writes --native --native-timeout-ms 15000 --strict --jobs 1 --verbose
wang format tests/fixtures/native-any-class.wang --check
openspec validate guard-native-any-class --strict
openspec validate type-system-generics --type spec --strict
```

Require exactly one Rust test and one named reflection test per backend, no skip or unsupported result. The Rust matrix checks three approvals (class, interface, class widened to its interface) and nine refusals using keys only. These include unknown origin, interface as origin, foreign same-name identity, wrong class, non-declared interface and an inconsistent explicit target. No live diagnostic for a rejected source is claimed.

Copy [the valid consumer](../../../tests/fixtures/native-any-class.wang) byte for byte as isolated `main.wang`. Use no project hooks, plugins or external inputs. Use a fresh home per invocation.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified native image>
```

Inspect the archive (ABI 2, sole entry equal to the copied source) and bin-aot output (AMD64 PE32+). Move the source copy out of reach and run the archive from a separate directory containing just that file. Source VM, cold archive and the direct executable must each produce exactly the following UTF-8 bytes with LF including the final line, no app stderr. Distinguish the one expected archive installation notice from app diagnostics.

```text
猫
猫
猫
0
ready
猫
```

This checks same-value aliases, explicit and contextually widened interface dispatch, a default empty string, reflective mutation seen through a second alias and independence of the original instance. Not a test of arbitrary dynamic sources, runtime type tags, hostile cache manipulation, all field types or other targets.
