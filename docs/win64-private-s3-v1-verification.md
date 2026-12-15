# Win64 serial-i32 V1: private integration receipt

**Measured source** `e800c0143cdb7a98129b41d69ad2346c8c8c0882`,
tree `97b40b483faf30157411c36a0c725a790fc7973d`. Measured on FOSHAN,
Windows x64 MSVC, 2026-12-15 (UTC+08:00). This document comes **after**
that tree. Neither compiler was installed. No production object was replaced.

| Compile-time dialect | Input | Source VM | Archive-only VM | Self-linked Win64 PE |
| --- | --- | --- | --- | --- |
| Default (switch absent) | `fn main() { Io.Println(42); }` | `42\n` | ABI 2, `42\n` | `42\n` |
| Private (`WANG_P01_TYPED_ASYNC=1`) | Original two-child observer, seed 4 | `28\n46\n` | ABI 3, `28\n46\n` | `28\n46\n` |

All six executions returned 0. Both cold reads used an archive by itself in
a separate directory and produced the expected single installation diagnostic.
Neither source nor PE needed that diagnostic. No plugins or incremental native
cache were requested. The two compilers also rejected each other's archive
before installation (below).

**Default negative control:** the serial fixture was only passed to
`wang check main.wang`, PID 30996. It returned 1, stdout empty, reporting a
void initializer, no Join on void and unknown TaskOutcome. It was **not**
executed on the default compiler. This establishes a dialect boundary, not
a successful default typed launch.

## Source and build identity

The measured tree is 25 first-parent commits after W46
`6c78a4e12823562426ce6efc089682c88e9f8c91`. In replay order:

1. Twenty source and evidence changes from
   `5f5121385d26eddd5908eb84726c5495ac0daefa..808eef9e2522df9a4d167b3990e6e313e6b911bc`
   (native case work and VM ownership, not activated by these runs).
2. Modern checked IR, VM and archive sources
   `a07e702807c8eba79ac066f6d4d6ba181edb5cab`,
   `e63456d60290c5b52e0c04b07811fe131f823dc5`,
   `ff4d8a8bcf07d9bf92f625309cd1ebaffa4cd240`.
3. Narrow Win64 port `f0905c25086682543fced6d1a147e1fc49735ee9`,
   reaching `b8d1e95b223ea6ef05708f5837365761638e2989`.
   See the [source handoff](win64-private-s3-v1-dependencies.md) for the V1 contract.
4. `7346452fdcfe6d9bcc3d3a2c895df286d7eaef70`, only
   `crates/wang-core/src/ir/typed_child.rs`, aligning the explicit empty
   switch with the AOT build script. Source rule: unset or empty is off,
   exactly `1` is on, other nonempty values are errors. Only unset and
   `1` were built in this measurement.

The first 24 replayed commits matched all 204 original per-path before/after
blob transitions. The final source still uses W46 loader and lock changes.
The two isolated dev builds used `cargo build --locked --offline -j2 -p wang-cli`
(debug info 0; private also specified `--bin wang`). No root-quiescence
opt-in or AOT compiler override. The private build used a fresh target and
a 3,724-file source snapshot excluding submodule entries and the tracked
FS object. The only source byte alignment there was to match the canonical
line endings of `sync_runtime.c` and `log_runtime.c`, after checking Git
blobs and LF-normalized content. The original working trees were not rewritten.

One serial source: [typed_async_serial.wang.txt](../crates/wang-core/tests/support/typed_async_serial.wang.txt),
Git blob `ee021fad6fbfea04001a21d146eefc29441f3317`. The LF input
(1,130 bytes) and the checked-out CRLF control have separate byte hashes
below. The source declares `ratio`, `scale` and `measure`; it starts
`measure(4, out)` once, asserts Join and exactly two queued values, then
reads the channel. The first child yields 28, the second 12; the final
print is 28 + 12 + 6. This is the original local-argument path, not the
later alternate second-argument expression.

## Runtime and link evidence

Only the private scratch FS was rebuilt, with MSVC 14.44.35207:

```text
cl /nologo /O2 /Gy /Gw /GS- /Zl /Brepro /TC /DWANG_FREESTANDING /DWANG_PRIVATE_SERIAL_I32_V1=1 /c runtime.c /Fo<raw-fs.obj>
ml64 /nologo /c /Fo<stack.obj> chkstk.asm
python -I -B scripts/merge_chkstk.py <raw-fs.obj> <stack.obj> <scratch-fs.obj>
```

Neither `WANG_FS_CASE_V1` nor `WANG_FS_CASE_LINKED_V2` was defined.
Both sets used the same current Types, Sync and Log objects. The six inputs
listed in `crates/wang-aot/build_support/windows_types.inputs` matched byte
for byte. Rehashing each name and content with u64 little-endian length
prefixes yielded Types' strong definition
`wang_types_input_v1_e9237c1b9292ba6d7c55f1a2a40dd76b68bd83394528ce53e045aa04beca1e3e`.
The merged FS owns `wang_hex_encode`, both stack probe spellings and all
three private V1 functions. Types owns `wang_hex_decode`. The new compiler's
dependency file, generated four-entry manifest and complete embedded object
bytes all matched the selected files.

| Component | SHA-256 | Offset in default / private CLI (bytes) |
| --- | --- | --- |
| Default FS | `C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183` | 24131394 / absent from selection |
| Private merged FS | `6077461B3B994E3656BC058A26784D87BE97F6FA881E6ECBC61CDA5629701D35` | absent from selection / 26095034 |
| Types | `7BD81639D506A3248858C157DCD123AEC008EAF7AD11B70524D86E9D5093EE7D` | 24363413 / 26348410 |
| Sync | `5421A8DC163F2F82362FD20EBA5EF4AFB18716A0C0BCDBB413E222F7B3B83FDC` | 24330219 / 26315216 |
| Log | `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572` | 24277734 / 26262731 |
| Raw private FS | `A099A52C7B8AEE2C8D0D03B9CE46B388431FA2874CCA026A84FF12EEBA2F2779` | pre-merge only |
| Stack probe | `CC9C11209CC66FAB8E7FC11EEC7A0167D13D77D73F51677BFE8ACFAF95413B9B` | pre-merge only |

Default: `wang run main.wang`, `wang build-lib main.wang -o ordinary.wanglib`,
`wang run ordinary.wanglib`, `wang build main.wang --no-plugins -o <native>`,
then the emitted `main.exe`. The sole undefined external in `main.obj` was
`wang_println_int`. None of the three V1 symbol names was found as an
exact ASCII string in the default CLI, program object or PE.

Private: `wang run ready.wang`, `wang build-lib ready.wang -o ready.wanglib`,
`wang build-bin ready.wang --backend native --no-plugins -o <bin>`,
then `wang run ready.wanglib` after moving the source out of the original
directory, and the emitted `ready.exe`. The archive contained one source
matching the input. The pack recorded `bin-aot`, `x86_64-pc-windows-msvc`,
plugins off and PE runtime retention. All runtime Wang switches were absent.

These are **static program COFF references**, not DLL imports or dynamic
call counts. The first 24 program text bytes matched uniquely at the PE
text start. The corresponding linked addresses resolve inside PE text:

| Function | Code relocations | Target RVA (decimal) |
| --- | ---: | ---: |
| `wang_task_start_serial_i32_v1` | 1 | 24064 |
| `wang_serial_enter_v1` | 5 | 22624 |
| `wang_serial_consume_v1` | 2 | 22368 |
| `wang_task_join` | 1 | 23424 |
| `wang_task_drain` | 1 | 23120 |

No case, packet, Hosted or legacy spawn import in the private program object.
The ordinary main's explicit Join and entry drain are not a replacement for
the serial callbacks.

## Cross-ABI refusal

Each direction used verified copies of the already measured images and
archives, a separate empty HOME, and a directory containing only that
archive. Both commands exited 1 with zero stdout bytes and exactly their
one diagnostic line on stderr. HOME stayed empty, the working directory
still contained only its input, no installation message appeared, and
the original four input hashes matched again afterwards. The header
check in `crates/wang-core/src/wanglib.rs` precedes source rechecking.

```text
ready.wanglib: .wanglib ABI 3 is not supported by this runtime (expected ABI 2); rebuild it with `wang build-lib`
ordinary.wanglib: .wanglib ABI 2 is not supported by this runtime (expected ABI 3); rebuild it with `wang build-lib`
```

| Reader and input | PID | SHA-256 of stderr including LF |
| --- | ---: | --- |
| Default / ABI 3 | 118052 | `B8461625511B07F7B05E3E276E5A7E0F80A6EAA0C7E582DA5ABE8C5E718216C5` |
| Private / ABI 2 | 76380 | `03F634BDC172DC973360427C27100A68D9F44D946E188575C859EDD8A0C3A261` |

## Job accounting and interruptions

* The first default Cargo process (103952) lost its transport about 39 s
  into dependencies. No close or exit receipt exists; it is **not a pass**.
  Recovery found no process on that target, no image, and three available
  build locks. The same-target resume (103664) exited 0. After 8 s one
  unidentified member remained in that build Job. Only that Job was stopped
  to reach Active=0; this was not a natural tree exit.
* The private lane lost transport during read-only preflight, **before** any
  build. After reattachment, the target was fresh and there was no previous
  instance. CL 72116 and Cargo 89680 exited 0 with both streams closed;
  each had one remaining build member cleaned up via its own Job only.
  Assembly 106364, merge 23752 and inspections 24724/7720/95984 exited 0
  without that cleanup. All 12 private Jobs reached Active=0. The private
  Cargo build took 100,494 ms and emitted 9 AOT and 3 core warnings.
* The application Jobs were enrolled before execution, waited and reaped.
  No application required forced cleanup or fired a watchdog. Default PIDs
  (source, package, cold, build, PE, check) were 25476, 32496, 19796,
  100388, 91764, 30996. Private PIDs (source, package, build, cold, PE) were
  127324, 53792, 71592, 77308, 54616; respective times to exit were
  689, 59, 274, 54 and 202 ms. Both opposite-ABI Jobs exited naturally
  within their individual 15 s limits. All application Jobs reached Active=0.

## Artifact ledger

All digests below are SHA-256 of actual files, not normalized output
reconstructions. Receipt names identify local evidence, not shipped assets.

| Artifact | Default | Private |
| --- | --- | --- |
| CLI | `B4BA0CCCE1705F14BEFD99D60EE6ED14DA33C185AAD73968FD40388FACE97EFB` | `B32A68FFFF382961997EE18B50B475382ACA7367B10A5536679534B2EE09BBF5` |
| CLI .d | `5106B8C6184A78E918FFF2DBC8D4483DF2430AC58DAC749B8CF3E8D6F4B5E87D` | `227DB6618C26104361D570A310CC21291B2744DF3756B6B21C964F57224D096E` |
| Executed source | `370132F08FE73BA990505F9D96B822ADE206EFF0430124CF4489AE37F0C05D87` | `F435BA28357E85791A816FCC0BD73FB88616DDC005DDD0F1A00F8528B4FA9D4D` |
| Archive | `E0F450492A241A68BEA216BF254F561845F51D04E84D52C1D6764DAF5F62A24E` | `AFEB65DC8DE24B1D9F8485FE7CA792BD2AAA37E81B98571DB2C8EAA61ECC1B9D` |
| Program OBJ | `CB22D78C7DE131908696356E7A2A0DE1D8CB212B2DA98AD35C53A8F0B30CB0CB` | `0F165C16671399C4A4B0EA390DEEA4E36681793EE9D84DD244575505C3C82D9A` |
| PE | `60D82DBB6B75979EE441EDF0C663808C32F7309071E27F1974CF197FC4C4961C` | `C2C9581BE677C3D1B55C68A9E3F348B84E646E8572A1BA9A4884366063FE1A78` |
| Pack | `9C1EDAB7512CB855257015F6430BAFC5AC98A997838610FEBC81C63DA3C8AC62` | `1E3C1338308CDA89A724DEDD2BE547C6E252297698BAB65BC57E77BA71E38105` |
| Each successful execution's stdout | `084C799CD551DD1D8D5C5F9A5D593B2E931F5E36122EE5C793C1D08A19839CC0` | `A68B921357DDB1BDAC2761738AAF17F73A554BDDE9CDA4DA7057990AD779DCC4` |

| Evidence | SHA-256 |
| --- | --- |
| Default serial check input (CRLF) | `7A9D86660029D3EF7A7FC70971CEF2FAA577BFDE4451CC5C1851B233F2675F5E` |
| Default serial check stderr | `F22DD05D899890E20FAEB97ED692C2B532AA158E056106F30306374660580F6A` |
| Default images.txt | `F3A6E6F7B1840C828E2266245108ACD6A9863D2EE6C0E552184BFE800F4B527E` |
| Default interruption.txt | `6EAF62ABC7D3C9EAF82F08AAB2010E75F0A14B69D168576F6555C2597F4BC4D7` |
| Default resumed-jobs.txt | `103F248117BAD22B8C2E346145651357FA0AE9C5CA2E882A2A9735393AB71271` |
| Private preflight.json (source and alignment hashes) | `624E34DB58BC4E8AD51080D492E603BD1B342D1D801B5BEE1B7AEB9455611577` |
| Private runtime-inputs.json | `E72956217F6C2AABAD334BC4369700B5225E847D3EC7ADAE82E696E896AA9786` |
| Private generated asset manifest | `F2CCFF9EC2E9AC1B83A131BC91E5454E1C52B352C06E7E2AF329C800D4623F01` |
| Private linked.json | `CDDA03E8AD5E68178F936DB85349AFA14094EACA9DC11D7F728374006E9889F7` |
| Private final.json | `ABDA9B9900E034B5A1BD1F31AC66C183E4195020CC8E8BF054189C984CC59B95` |
| Cross inputs.json | `5C56EAF146190C3A573E93D6D538514DD2A2FE97712E73F13FCA5D6ECDBB8F9C` |
| Cross jobs.txt | `FCF7BE8CC7405E2AAAFAB260654321A41B6A0249D63F7D98FBEA4350E98FAF12` |
| Cross final.json | `FEFA79FDCA217DE84C46C9171E3062F9B2E2623E87DA9050BDFA0413E09D631A` |

**Limits.** This is not a promotion of typed async. No Hosted execution,
alternate S3.1 argument, CaseV2 transfer, native test recorder, additional
graph, cancellation/failure witness, warm-cache route, general task cleanup,
full Windows suite or other platform was exercised here. The Git source
contains other work; its presence is not an acceptance result.

## Subsequent S3.1 run: lazy argument of the second child

This is a separate positive measurement, **not** part of the preceding
run. It reused the private e800c014 CLI above, without rebuilding the CLI,
C runtime or stack probe. The source checkout was at its documentation-only
child `2fdbae558a721c33323af63b9d7e2c2cca7b1396`. The transport interruption
before this group occurred during read-only preflight, before any case ran.
After reattachment, hashes of the CLI, .d, generated asset table and all
four full embedded COFF inputs matched. The six-source Types marker and
strong symbol owners were checked again before the first application.

The [argument fixture](../crates/wang-core/tests/support/typed_async_serial_argument.wang.txt)
is blob `b7afc664b4f3b6591fa5debb92d45ae86ca30437`. The second input
changes only the digit at zero-based LF byte offset 1122, from
`measure(4, out)` to `measure(7, out)`. Both keep the original
`match (x > 20)`, both producers, Join and channel assertions.

| Seed | Selected argument | Unselected arm | Source VM / cold ABI 3 / Win64 PE stdout |
| --- | --- | --- | --- |
| 4 | true: 63 / 3 = 21 | 84 / 0 | `28\n46\n` in each |
| 7 | false: 84 / 3 = 28 | 63 / 0 | `14\n32\n` in each |

Each input used separate, initially empty source, package, cold and binary
directories. The measured CLI ran the source, wrote one ABI 3 archive with
identical source and built a fresh `--backend native --no-plugins` executable
without incremental caching. The original source was moved away before
running the archive alone. All six runs exited 0; only cold installation
printed its one expected stderr line. The zero divisor is always confined
to the **unselected** arm. Successful Join, exact output and the absence of
a panic are evidence for lazy selection here, not a test of the failure arm.

Both new program objects carry the same executable-section references:
serial start ×1, enter ×5, consume ×2, Join and drain ×1 each. Resolved
Win64 text RVAs respectively: 24512, 23072, 22816, 23872 and 23568. No
case, packet, Hosted or legacy spawn import. Static references are not
invocation counts. The pack hashes are equal because the reports match;
the input, archive, object and executable hashes distinguish the two cases.
Pack SHA-256 for both: `384B83B60A5A88B9675300BF4EE29EC8471A1B941CF237F70BE168C48C785E09`.

| SHA-256 | Seed 4 | Seed 7 |
| --- | --- | --- |
| Input | `73F7F52C442A319032D43534F3F6494D0612339EAB42E4A737A95CD8396D3BBF` | `51F752B4F76C72B1BAE26928CE467878E66814CDE5D789D6CDC2DC9EEE987B9D` |
| Archive | `0E5FDE0196758CA2D5E4469D792563670A7056B88DDE51BDDA4BA9C7DBD655F0` | `FDD46C916E0BCA43580ABFF7182897DBF8ABA9F95ED295404704A64C7D4CE28E` |
| Program OBJ | `1FE75EE23CC8275D967A3E22AB2152E09451B700F1512A70C8E20D77096E5A50` | `DC0830B1ED06986AA488E114EFE961DDA82DA06434CD93A71CDC4A580CA2C15A` |
| PE | `96197AEFCBF12092F45E872A5F4E79EF6080CF7CB246874FED72DB72C62904B2` | `AECE97B97D13C3BEDD856AC4F762364325C6B69D5A6E330A93A973AA808C2C59` |
| Each stdout | `A68B921357DDB1BDAC2761738AAF17F73A554BDDE9CDA4DA7057990AD779DCC4` | `01A09CE5289AAD66E8C2E7337EA7C853425E5F5FB4AC17A3D4CCB9290BDCDF82` |
| Link audit | `7BBD4B98329FF9A2736F142543D96D165CA9D966B795800DBA0AE9C1F22482CE` | `7FCB27E2832BECA9772CE6C72B1662C163CB79729ACC7531154642108057B5FE` |
| Case receipt | `3875E3F6764F19A11FE05D92B1548C81AA652C7EA8CE95605D80F450A295DC2F` | `7A74456E1939E5B6EEFDDFAB6ABA8C4427A58627E80CE73E2B655311AA3BA72F` |

Job PIDs in order (source, package, build, object inspection, cold, PE):
seed 4: 54140, 97652, 24304, 41464, 120600, 10028;
seed 7: 109888, 80504, 8168, 82092, 18736, 98160. Including CLI inspection
77692, all 13 Jobs were enrolled before execution, returned 0, reached EOF
on both streams and Active=0 without forced cleanup or a watchdog firing.
Source, cold and PE took 57/54/187 ms for seed 4 and 58/61/216 ms for
seed 7. These are gate observations, not benchmarks. Combined receipt SHA-256:
`18A411764BD1C8B7C05D96E7C478FB8941DBB1FE2885D922DA599E918925B7EE`.
No default, cross-ABI, Hosted, CaseV2 or broader graph run was added here.
