# W48: datetime pattern tokens on Windows x64

Foshan, 2026-12-15 (UTC+08), MSVC x64. The [focused gate](validation.md) passed on the first run. The input was clean commit `5eb1a166956ee5231c8fdeea042c813f728002f6`, tree `a42473d86af62aed37e4717303abe00ee6c3a8dc`, based on `7f7cb4940f0439fa0a0402a9641683486c9a3354`. The later documentation commit was not a second build.

## What changed

The [Wang pattern parser](../../../crates/wang-core/stdlib/datetime.wang) uses the formatter's English month and weekday names and advances by the actual matched text. It checks weekday digits 1–7, literal scalars, closing quotes and the final input position. For example, parsing `2024年September` with `yyyy'年'MMMM` now yields month 9. The earlier four-scalar slice and January fallback were identified from source; no old executable was run.

Weekday labels do not override or validate the calendar date. See the [migration and whitespace rules](../../../docs/datetime.md#month-and-weekday-names-in-patterns). No new parsing API, ISO or arithmetic change, time zone database, normalization, cost guarantee or runtime change is implied.

## Pinned build

One new private target, default features, no inherited Wang overrides, dev/test debug info disabled. The only Cargo command was `cargo build --locked --offline -j 2 -p wang-cli --bin wang`. It exited 0 with existing compiler warnings. The dependency file pointed to the tested checkout. The CLI contained the exact datetime, os and cron sources and all [four existing runtime objects](../lower-win64-text-stderr/verification.md). The six-input marker was recomputed and matched the types object and CLI: `wang_types_input_v1_e9237c1b9292ba6d7c55f1a2a40dd76b68bd83394528ce53e045aa04beca1e3e`. No C or COFF rebuild.

| Input | SHA-256 |
|---|---|
| Frozen CLI | `609E434EA8DB39BE4E688B1A5A7EBD5C8B8BDB49BC4ADA9EF63ABF67B5633CD6` |
| Frozen wang.d | `43CFFE9038F8EFA0B02C83CF588D52E42D9EF8AAA6B02B3E6BA6E370E0823E84` |
| datetime.wang | `E5F88CC7018B2064986F6DAC420E9F778AFF88C91D2B9D800682CFED7834C4F1` |
| datetime.test.wang | `44F6F77BDA0F6B50E474CB4992EBFEEEFCE6FF1A332CDF6B7BE08E3A4D634188` |
| datetime-pattern.wang | `E8F93F3C6E03A2AE193CFA690EDAF82CE50FA8CD6F1B51A2C1613AABC184C8EB` |
| stdlib_datetime_cron.wang | `96ADFE08A6B00B5FBC7A2EFC138C70CD203545726E265957CB0F64C926432869` |

## Results

- The [handwritten package file](../../../crates/wang-core/stdlib/tests/datetime.test.wang) passed **15/15** in the VM (zero skipped) and **15/15** with strict native execution (zero unsupported). The five new cases include a weekday/date mismatch accepted as a label, fixed offsets, embedded NUL, decomposed accents, emoji and explicit edge spaces.
- The [fixture](../../../tests/fixtures/datetime-pattern.wang) round-tripped all 12 months in both name forms and all seven weekdays in three forms. Each mode reproduced the independent .NET Gregorian epoch and offset reference, **45 lines, 780 bytes**, SHA-256 `50B4F64C7F4EE3D9C4B61936AF8BE33C018D8268DCB23083F0D38257D8BAE362`.
- The unchanged [datetime/cron example](../../../examples/stdlib_datetime_cron.wang) preserved the [earlier baseline](../validate-iso-calendar-fields/verification.md) in each mode: **five lines, 86 bytes**, SHA-256 `7E322F4B8ED6E4E4689C613605D5B3A6F7C626B6501D4F84046FF1DA3D011A62`. This covers healthy ISO, formatting and scheduling use, not the new parser branch.
- Each entry ran once in source VM, once from an isolated ABI 2 archive with no source file and a new Wang home, and once as the actual self-linked AMD64 PE. The built-in imports stayed unchanged. Each archive contained exactly the tested entry and both imported sources. Pack metadata identified `bin-aot` and the PE runtime; the image headers identified x64 PE32+. All six normal runs exited 0. Only the cold runs emitted the archive installation notice.

| Artifact | Fixture SHA-256 | Example SHA-256 |
|---|---|---|
| app.wanglib | `6FE97D5E37DB4DEBB11B7DE63E207DC48849C82EC9D968C38DCEE68B7F20ED69` | `5D3C821448CF5DE532CCA3E882B1401654F6C37903C2C8822EF0B1E62960213E` |
| native/main.exe | `A6C7330FB49E7A6E11DABE9764BD0D6B0BEC95347C2F0C39F9118D0AA746FCF2` | `232F1AD12C563F811828F8F0221DEB72B8534FC761491EBA2D803400F3E227C7` |
| native/wang.pack.json | `DFD16F3B80670B2AD9D8DA77EBD3DA9646EB47236CEDCA7114517E9A7FB319B4` | `F8999E97E0232491B4F1614C2181E313E66BC3C4BB94CFF26CB5DDF1048A3302` |

## Refusals and boundaries

All **19** selected refusals exited 1 with empty stdout and the specified Wang diagnostic on stderr. No crash, timeout or arbitrary nonzero status counted as a refusal. The fixture PE and archive were each built only once.

| Diagnostic | Source VM, isolated ABI 2 and PE | Source VM only |
|---|---|---|
| `invalid datetime name` | `month` | `day` |
| `invalid datetime weekday` | `eight` | |
| `invalid datetime literal` | `wrong`, `separator` | `short`, `unclosed`, `space` |
| `invalid datetime input length` | `nul` | |

The other seven fixture selectors did **not** run: `month-case`, `day-short`, `zero`, `wide`, `two`, `accent`, `suffix`. This gate does not establish every error path, all calendar tokens, full P0 strings, E02 or platform parity beyond this Windows slice. No broad suite, other OS, hosted CI or engine was run.

## Checks and process receipts

`wang format --check` on the module, package tests and fixture passed **3/3**. Strict validation of `match-datetime-pattern-tokens` and `stdlib-datetime` passed **2/2** on the tested input before the evidence-only update.

All 37 gate launches were enrolled in private Windows Jobs before execution. Cargo had a 540-second limit. The other 36 calls had 20- or 30-second limits and drained naturally. After Cargo exited, its one remaining compiler helper (`vctip`) was stopped through that Job only. Every Job ended at zero active processes. A second check of the 37 root PID/start-time pairs found none alive. Counts include the build, not the two earlier OpenSpec scaffolding commands.

The local receipt index `receipts.sha256` covers 245 files, ordered by ordinal relative path and excluding itself. Its SHA-256 is `2CF3496C21E2485E8EFF968EC9438178D08D885EA1479F36083E43EF407AC908`. Only the CLI and dependency file were marked read-only. Artifacts, logs and process receipts were hashed, not checked into the repository.
