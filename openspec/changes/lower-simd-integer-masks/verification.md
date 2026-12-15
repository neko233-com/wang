## Planned focused Windows x64 gate

- `cargo test --locked --offline -j2 -p wang-core --test simd_integer_masks`: three tests, all source checking/IR only, including rejected arity, wrong width/type, unchecked mode and unchanged capability/shadowing. Do not execute rejected source.
- `cargo test --locked --offline -j2 -p wang-aot --lib simd::tests::integer_mask_pipeline_lowers_to_vector_predicate_select_and_reduce`: one controlled Win64 test inspects the actual admitted kernel's CLIF for three packed I32X4 compares, vector bitselect, and a single vhigh_bits into I32. It rejects any extractlane/insertlane or helper call inside the kernel. It checks the same admitted function in a real AMD64 COFF including packed move-mask encoding, but neither links nor launches the input program.
- Use one shared default Windows CLI for five bounded healthy jobs: source run of exact `tests/simd-int32-mask-pipeline.test.wang`, build-lib, isolated no-loose-source ABI 2 cold run, build-bin --no-plugins, actual AMD64 self-linked PE run. Inspect the raw archive: WANGLIB version marker, ABI 2, sole byte-identical main.wang, server target, no package edges and `required=["Simd"]`; the ordinary empty source policy stays empty. Capture both streams, exact Job enrollment and eventual natural zero before any cleanup. Only cold may emit its expected archive banner. No C/asset rebuilding, optional tests or invalid source executions.
- Scoped strict for the new change and canonical `type-system-generics` (once if shared).

## Independent golden words

The fixture compares (MIN, -1, 7, MAX) with (0, -1, -8, MAX-1). Only lane 0 is below; the reverse only selects lanes 2 and 3. The arbitrary mask (1,0,MIN,2) proves neither sign testing nor bit blending is sufficient, and its selected words are (-9,91,13,MIN). A normal ordered float predicate contributes lanes 1 and 3 with the two signed zeros equal. Empty and full masks produce 0 and 15. A scalar state checks all six ordered eager observations across comparison, compression and selection.

Fifteen LF lines, **48 bytes**, SHA-256 `C12BC9CD173D1740B00CFB9701F3C78200C702985AA7D5C8FD5717591FE3CF4F`:

```text
-1
0
0
0
1
12
13
-9
91
13
-2147483648
10
0
15
6
```

Not run at this source checkpoint. Not a claim about all SIMD shapes, numerical reductions, floating modes, task/effect safety, throughput or other architectures.

## Measured isolated compiler evidence, Windows x64 MSVC

Source `2e79901b0806e8142e2c3063886cc181cb7e676d`, tree `5ddc4c99350f1ce137222939797379009ec5652c`. This is the independent source checkpoint, not the later shared CLI gate.

| Scoped result | Actual artifact-index SHA-256 | Actual Job SHA-256 |
| --- | --- | --- |
| Core static suite, 3/3 | `3949A246AC412E2CFD91B3560AE2590467E37302A0B498423694B59586F5964F` | `5F00732C377783D67EE7746440B7FF700DD65C050CB0CC0D0C907C2B7A6CEA5A` |
| AOT object-only suite, 1/1 | `C4B67328D872FCA520EC2BE6BC7B59A26A83FA971398AEF7987AFDA72DFF5117` | `E6344AE735BE52FAB24F926F7EF92116628CFDCE62B3CB07F6BEB4F14FFB70E7` |

The three core tests admitted the exact signatures and eager operand order in checked IR, preserved builtin policy and ordinary local shadowing, and statically refused wrong kinds, arity, erased operands, async use and unproved effect admission. They did not execute rejected inputs. The frozen core test binary SHA-256 was `1F56E516AADDFD193ECFF490B32727BEB0744B5E75F798A1EE2F57CE08E73FFF`; its dependency file was `BEFAD24AAF0A3BBA3637EB2F4961D4EDF5CE79F5F5DBCEEDB347F7101A57C546`.

The isolated AOT test inspected actual production lowering of the admitted test kernel: one signed I32X4 less-than and two I32X4 nonzero compares, one vector bitselect and one I32X4-to-I32 vhigh_bits. The test rejects lane extraction, lane insertion and calls inside that kernel. It then emitted a real AMD64 COFF and located a packed mask extraction encoding within the exact kernel symbol's code, accepting the existing legacy or equivalent VEX spelling. It did not identify which spelling was selected, link an application or run generated Wang code. The frozen Rust test binary SHA-256 was `BA0DB495AADE65AEEE21DFC7E7A4A495EEC49B1A3BE6F64551FC34966FC96FE5`, dependency file `AC29C2DFA4C62A41591F233A2EBACEA77EB3F6D6B9276AD9AD1E24E5E416D50E`; the object was inspected inside the test, not published as a generated asset.

Core PID 38020 (17,987 ms) and AOT PID 26292 (30,853 ms) each enrolled before execution, exited 0 with both raw stream EOFs, and had naturally reached Active=0 at exit and EOF. No forced cleanup or retry. The AOT launch observed one other already running independent Cargo root. CLI, actual source/cold/PE equivalence and strict specifications remain pending at this checkpoint; neither P0 SIMD nor P0 numbers is signed off here.
