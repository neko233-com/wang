# TryGrow | focused Windows x64 receipt

Measured source `de81f4fa696006f187cd217f2fc2aa9cebda8102`, tree
`0500aac980415c345ded3062ac4e1f21f29ebaaf`, parent
`a1b787591eebf9e4fdd224a25114491d18851b14`. All digests below are SHA-256.
The receipts are identified by their local basenames, not checked-in binaries.
All launches used private pre-enrolled Windows Jobs with deadlines and both
output streams drained to EOF. No process-name cleanup.

## 2.1 | Checker and change

One `cargo test --locked --offline -j2 -p wang-core --lib --test byte_growth --no-run --message-format=json-render-diagnostics`
completed successfully (PID 71352, exit 0, natural Active 0). The first
collector then stopped before any test: it expected `debug/deps` rather than
the actual `debug/build/wang-core/<id>/out` location. Without recompiling,
the collector normalized the original JSON paths and verified both test
targets, manifest, sources, private output directories, same-stem dependencies
and byte-identical copies. A shell quoting issue before delivering the
test-only script launched no tests.

The first actual test invocations used the frozen programs with
`--exact --test-threads=1` and only the following names:

- `wang_core-c53bca1528693136`: 1 passed, 113 filtered, PID 94720.
  `ownership::take::growth::tests::growth_does_not_authorize_a_replaced_body_with_identical_source_and_ids`.
- `byte_growth-e95c08f078080a74`: 5 passed, PID 28664.
  - `growth_authority_is_private_to_each_checked_body_and_not_its_numeric_ids`
  - `growth_rejects_exposure_even_when_the_other_binding_goes_out_of_scope`
  - `growth_requires_a_direct_immutable_new_not_an_arbitrary_byte_owner`
  - `growth_requires_a_synchronous_standalone_bool_binding_and_settled_int32_length`
  - `growth_uses_resolution_not_the_spelling_of_a_user_function`

Both exited 0 with no failures or ignored cases, empty stderr and natural
Active 0. Rejected Wang inputs were checked only. The single scoped
`openspec validate grow-unexposed-byte-owners --strict` passed (PID 4840);
the unchanged canonical language-core spec was not rerun.

| grow-core-de81f4fa69 | Digest |
|---|---|
| Cargo JSON | F9B95A8DE9C222B758679309FAB9F59CFD1A30ED913E1341DE864F71BE13814E |
| rust.job.json | 61ECDC6448403B9B82D6270F8767122445CD4F7896F6F089B19FEA1A7699BA24 |
| freeze.json | 3BF17EFBC738282C276A2C7B3B3B3769569066D8060830D90D1C58348F5ED457 |
| wang_core exe | 2C4A63E092D5F59C005F9B249E36241717069678885BBFAC548E3F5D20ABCEC4 |
| wang_core .d | 26097FE9AD7FB534BDB39CEA103434B60C6E481ABFCE0157838D1CE5D1E39C2C |
| byte_growth exe | A34C950DCA663628E80865912926D85B0EC9F8E219BC8B238D0D47F4E7D5CE71 |
| byte_growth .d | 441E932194874FA8CCA33FD2B52BE655333E7FE930BB3889A5CCE5482A74EF75 |
| receipt.json | BAB57DFD9C1420E06B62A1F50A770B3EDCAC8455220ECDC274D5A1C7DAA7A377 |

## 2.2 | Native inputs and unexecuted C fixture

One private `scripts/build-aot-runtime.ps1 -TypesOnly` produced a 376868-byte
AMD64 COFF with exactly one defined external Types marker:
`wang_types_input_v1_0c74450d7442725700bd8a0ab26d1419de93220c04b846761db3062a9c201620`.
All six raw inputs matched before and after. FS was tracked, Sync and Log
were copied without regeneration. The primary checkout retained marker
`wang_types_input_v1_f776151b8d120d7b9010cd288d1878ef53953a6e99dfd88ae8f92d699bbe76b4`
and its prior Types object throughout this gate.

The standalone `read_window_runtime.c` fixture compiled and linked once
using MSVC `/nologo /TC /W4`, with C4310 at line 65 for the explicit
`(char)255` conversion. It was **not run**. Its closed-window allocation
and growth release counters remain unverified; task 2.2 stays open.

The Types script (PID 59468) and separate fixture compiler (PID 93168)
each exited 0 with both EOFs. Neither Job drained naturally. After 30 s
each had just its own verified compiler helper (vctip PIDs 132816 and
18864 respectively). Membership, creation time, image path and hash
were checked before scoped Job cleanup; both Jobs reached Active 0.
Neither compilation was repeated.

| Artifact | Digest |
|---|---|
| grow-types-de81f4fa69/types.sha256 | D0C32F52ED985DF404015692D42F1C0DE583D8E07E190C7B9ABECAA0E2A31CAE |
| Six raw input hashes (inputs.txt) | A2D22272DC2618C1E3AADE7089169C6A6FDD6DF1D87DB8CC500DBB23C878EEAD |
| bytes_runtime.inc | 2F57382DD999C1E9D47C84438CD2E1CE02B128C89E46C9BE3C6B7BCCAB4E51DC |
| Prior Types | 3CDD48F8ACD63DA8756F7FEB45ED8D27710C3924903511C06C1395F583ED6A26 |
| New Types | 5693C535ED16D6410F79FC8774BE60E2EE18A868F8A19E5ED2F2A8B8E080CC96 |
| FS | C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183 |
| Sync | 5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC |
| Log | E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572 |
| grow-compile-c-de81f4fa69/compile.sha256 | DC0C6CD4A0D39A32AB7A51FA858B23A94DB8E3D1173180069271DBF62D068861 |
| read_window_runtime.c | 882DBAD92CA35D75AD0D30A67BCDA888A6C784C97FD16DC378D86960060B840E |
| Fixture object | C4148B1EF34BAD219CD2EDEA39D060B7E2A00BD8FC1EF35A071F9171D2CF7E2F |
| Unexecuted fixture image | 4B08EA6667A648216B42CD2FD1CCAF5DC6AB2112AB95DE6D81F62E75B9A71332 |

## 2.3 | Windows consumer

One default offline locked `cargo build -j2 -p wang-cli --bin wang`
(PID 13732) produced a fresh PE32+ CLI. The dependency file, new marker,
absence of the old marker and complete bytes of all four embedded COFFs
were verified. Cargo retained 3 core and 9 AOT warnings. A here-string
transport parse error before staging the consumer script launched no Job.

The exact LF bytes of `tests/bytes-grow.test.wang` became the single entry
in package `byte-growth` version `0.1.0`. The five first launches were:

1. `wang run probe` (117028).
2. `wang build-lib probe -o app.wanglib` (86828). ABI 2, one module,
   server target, exact entry source verified.
3. `wang run app.wanglib` (58164), only the archive present in a new
   working directory with fresh home. Loose entry and manifest were
   renamed and absent before this launch. Only stderr was
   `[wanglib] installed byte-growth v0.1.0 (1 module(s), entry src/main.wang)\n`.
4. `wang build probe --no-plugins -o native` (83840) from a new identical
   copy after cold exit. Checked bin-aot, x64, no appended payload.
5. Launched the isolated `byte-growth.exe` directly (82704).

CLI build, five consumer Jobs and the scoped strict check all exited 0,
both EOFs, natural Active 0. VM, cold and PE emitted exactly
`byte growth passed\n` (19 bytes) each. The program checks completed
write/read windows, 2 to 5 to 9 growth, preserved 41 and 255, zeroed
tail, equal-length success, shorter request refusal with unchanged bytes,
and a raw subview only after the last growth.

| Artifact | Digest |
|---|---|
| grow-build-de81f4fa69/receipt.json | AF370875AFD6395BD1B093EC80AF7C01BF40C101C1650653308A4E8675135DE4 |
| wang.exe | E1A114E7206FCE6BE02F909CC10369E347D6A823B9C3C874A6C4239699B78D1E |
| wang.d | FF55933494795094DE7E230A390B2A9DDF45E9D17F46A92655BF1A6DC1ED527A |
| grow-consumer-de81f4fa69/receipt.json | A85C1C22358939FDA753525339F25C349537958CAA46D428B237F306E8839311 |
| src/main.wang | A0154F1F8F7E001F5285E968AB0473E94A02EA8FACCE1A51AFDA5C89CD38201F |
| wang.toml | BB21EFB3923C37BB911A87CFDAB4AF0B8F618FF4DF44EBF2C97BA7348D3B299D |
| app.wanglib | 50B7947E5AFE4884B26B8E1B782AC81B585B16D6BF2EC1926AE06259320F7BD8 |
| isolated.json | F1B2747ACE4D69EB41925AD79E99CE59267B9D82DFECDB58A25ED9EA017795C3 |
| byte-growth.exe | B5243B3F556D4F2A5E2C0DFE38900DE023FF9430C05EB10EBBE478A38C6CF29A |
| wang.pack.json | F01B1AB655A11AAF4BD3A2F98CE275262D890767EF429BAEB9147DC9B9481BA1 |
| Each runtime stdout | 1604BBAC13854C757DD67F2B31E1802B0B71415FDF65813235CB1A89E645E499 |
| Cold stderr | 55E98C3079B732D22ABE5F0665282C5B5E4D16DA396972B626D26E91614C6235 |
| Scoped strict stdout | 34805484BCB631B34EFB038019340582FB0B8B20368B6303BD9A87EC69AAAF4F |

This is a checked, unexposed local owner slice, not a general Views
sign-off. Unknown aliases stay rejected. It proves neither dynamic
invalidation by generation, allocation-failure recovery on every platform,
nor return of memory pages to the OS.
