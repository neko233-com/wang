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

## Measured shared W68 Windows x64 consumer evidence

The first actual consumer group ran on combined source `af424038e6ff1bead72aae86dd0700e74402ddf2`, tree `7563371d51518d7f4d367aee1400989f4609eb24`. All five application steps reused one frozen CLI, SHA-256 `DBCB35E250B98DAEE30E38927F4DF13A1B22038A10CB9C387F4C0416832A8C82`, with verified aggregate dependency SHA-256 `1D870B59301131BEAB8C222EC5A68A1E9D91A659D301E291DE75DE4516B8EEFA`. Its producer receipt is `DB33B84937C59545454F554A1B49DACD0B956926B14B28FB9C279FC156E1C9C7`; matching dependency files include the actual checker, core IR/VM builtins and native SIMD lowering. This gate did not rebuild the CLI, run the host, or load a host DLL.

The **source VM, isolated source-free ABI 2, and directly executed self-linked Win64 PE** each matched the 15-line, 48-byte oracle above, SHA-256 `C12BC9CD173D1740B00CFB9701F3C78200C702985AA7D5C8FD5717591FE3CF4F`. Its output distinguishes signed comparison and equality, preserves entire selected lanes for arbitrary nonzero masks, verifies the existing ordered float predicate's mask crossover, and observes six ordered eager inputs. The cold archive install banner was the only application stderr (63 bytes, SHA-256 `E7D3515F7FAA0A7FDF779314405B9E8243DB6045C2D9A13818F80EF279927825`).

| Actual artifact | SHA-256 |
| --- | --- |
| WANGLIB ABI 2, one byte-identical `main.wang`, no loose source at cold launch, `required=["Simd"]`, no package links | `3D1BC9D834570E06F3DF71B75AF19E80003C7B0AC12314AC109B4A42AE5676AD` |
| Archive pack manifest | `2DD31C9F6EB99E38E6C6052A517A0C1D0F98989A8E2662576F820FA6B5F3F892` |
| Actual AMD64 COFF, 2,888 bytes | `D18DD384DAEEDCAD3EF23FDF4F748CD8833BCE908D644501A88AC44D3606738A` |
| Actual PE32+ AMD64 image, 9,216 bytes, only eight ordinary kernel32 imports and no delay imports | `6F9F25C7331B46B0F835ABDF5E1F2B995E24801E19D184647C4872CA64D32441` |
| Native pack manifest | `C32B6C9728C745F6855ECA0C4C6DFDBB44861B961D31538F54FC8973FD61698A` |
| Case index (including all five actual application receipts) | `8AED149470C1178AEF44941CC5833710DA6DE7DD90EB6BFA1E3CF74D8D6DB5E9` |
| Strict index | `6B7475FC993716D75C8837F46433495700ECC75B6FBF7D73D43C37A3F7C08780` |

All five healthy jobs and both strict jobs enrolled before execution, exited 0, reached both raw EOFs and naturally drained to Active=0 without forced cleanup. The application PIDs were source 118516, archive 70876, cold 18020, native build 88820 and PE 78596. Only the PE had a transient Active=1 at exit/EOF and then settled before cleanup. The dedicated `lower-simd-integer-masks` strict (PID 78744) and canonical `type-system-generics` strict (PID 111272) each ran once. Foundation was not run in this lane.

The earlier object unit proves packed mask extraction in a real representative kernel, not a specific instruction encoding in either run; the shared consumer proves the compiled application's outputs. No rejected Wang program, cross-platform version, other numeric reduction, additional effect mode or full P0 contract is certified by this receipt.
