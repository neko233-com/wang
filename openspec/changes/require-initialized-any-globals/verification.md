# Dynamic globals: Windows x64 verification

The [healthy source](../../../tests/initialized-any-globals.test.wang) has
two distinct observations. The VM integration test reads the five stored
values after initialization. The source, cold archive and standalone program
print the **order** of the four calls through an independent `int64` trace.
The trace neither casts nor prints an `any` and cannot prove native payload
retention or unboxing.

## Checker and VM

The [focused Cargo invocation](tasks.md) on
`414cd2b5817e262b17ff4af537092cabe36973c8` (tree
`3c77e604ead881c23e591f361a331d50b69b4c2f`) used
`--message-format=json-render-diagnostics` to identify the actual two test
images and dependency files. All 17 passed with none failed, ignored or
filtered.

| Target | Passed | Executable SHA-256 | Dependency file SHA-256 |
|---|---:|---|---|
| `initialized_any_globals` | 5 | `39E63D4BEBBE6AB1D0D460770EF5ADCE126982951B41B41C0BA259227A035465` | `7628D72DCF39C5562757625FDB540CF30A98125583E7EDEB049F4D6FAF54697E` |
| `f2_global_init_order` | 12 | `9F959E265C194ACA5570CBF8CB20C10627786E8DC94355F4823775CD44B94397` | `2FCDD7914DE4C48F4167E9292DBEE2C6BCC5FD6C74C0E650703EDD08DC920B7C` |

The new suite checked six missing initializers and five premature reads
(including the transitive reader and declaration notes). These 11 rejected
inputs were never loaded or run. The compatibility control accepted empty
collections, a scalar default, JSON storage and an initialized hot slot.
For the positive fixture, `Vm::globals()` held integers 0, 0, 7, 3 and 3
for `zero`, `snapshot`, `local_copy`, `later` and `last`, respectively.

## Nine healthy consumer jobs

The tested core revision is a direct parent of
`28e028bfd2408e831dce4b630e5503521ce0c334` (tree
`d91ad57751804851c21ee6fda0a7a22ec5ab249c`). The checker, initializer scan,
test input and specification files matched. The same frozen default CLI
was used throughout; all four embedded runtime objects matched byte for
byte. There was no repeat of the Rust tests.

1. Strict VM test, one worker: 1 passed, none skipped or failed.
2. Read-only format check: 1 checked, 0 formatted.
3. Source VM on a byte-identical copy named `main.wang`.
4. Archive build: `wanglib/1`, ABI 2, one module (`main.wang`), exact
   source, no links or required modules.
5. Default `--no-plugins` build: self-linked `bin-aot`, COFF/PE,
   `x86_64-pc-windows-msvc`.
6. Cold run with a fresh home and only the archive in its directory,
   external input removed from its source path. Stderr contained only
   `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)`.
7. Standalone `main.exe` copied alone into a fresh directory.
8. Strict validation of change `require-initialized-any-globals`: valid.
9. Strict validation of specification `language-core`: valid.

Jobs 3, 6 and 7 each wrote exactly `1234\n` (five bytes, LF). The source
and PE had empty stderr. The Cargo group and all nine consumers were
assigned to bounded Jobs before execution. Each returned zero, reached EOF
on both streams and ended with zero active processes without forced cleanup.

| Evidence | SHA-256 |
|---|---|
| Healthy Wang source | `502EFBF92A60A1EFB522028FA3FD89800E1C3FD1B7A64855C318BF3E1ACF13CF` |
| Frozen CLI | `C8088DE3BB6100E8D818EEFAE50C111E127432BDDF0A281352ED35604108EA47` |
| Aggregate CLI dependency file | `0C8A38EB6AAC940CE9F1830BB48A249E6744F59FA7CB9921EE0FF3DB5523E112` |
| Shared build artifact map | `42160AC844EF95BC1D513076F0999D606624C1EDE43080F50E2F9B217617328E` |
| Archive | `819621304EECAFC28997EBA0D2A0B25C70409E19E7B5416CA793ED526B14B2DD` |
| Native pack manifest | `A334C07AAAC3E5FE40D15A2DCA57B74FF3CEA66E7DEFA97654FD1A53181718D2` |
| Standalone PE | `54AA2755C073637D456A539822D46476662FC9B82261484FFBB2B5567A24D2B1` |
| Each program stdout | `A883DAFC480D466EE04E0D6DA986BD78EB1FDD2178D04693723DA3A8F95D42F4` |
| Core index (21 files) | `D4B69DF882A21956C7B461BD58AF2A6E281522AD3FDD551F57055014614F87A2` |
| Consumer index (61 files) | `E7A0B864865F64C7F393870AFCAF6D721D36921B853B9B40C7A70064EC7707D6` |

The requirement applies to the outer global type. It does not change
dynamic query absence, array elements, dispatch reachability, JSON null
or hot migration, and this is not a general nullability proof.
