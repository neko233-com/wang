# W81 Windows x64 local verification

Final product: `d036026d827b35486440c46ac6fbe7ad70064d52` (tree `6dd18276c85a8dceb69475593dd6bf87c0bd18d0`). Earlier measured product: `75de9cdbd2023f6eb4105e5015014c82afeb3268` (tree `92ad887db5afcfcf99947e613e9f5ed325d75666`). Foshan, Windows x64 only. Results remain bound to the artifacts actually consumed. No full repository run, GitHub Actions, actual MSI installation, formal Windows release sign-off, or other-platform validation.

## Stock and the signed64 correction

| Product | Windows CLI SHA-256 | Original compiler receipt SHA-256 | Natural cached confirmation receipt SHA-256 |
|---|---|---|---|
| Earlier `75de9cdb` | `CF2088425B79F28B8119D5A3F256C8D84C78E78192BEB950551FBB2260815574` | `22BF8D50F510197017B45F906234D95B83B5353800767FBA362E9DFF95FFDA9B` | `EA7C2585E1B15AFF6E674CC015C09B6A56A634E2DD94171006DE0B22A9639BF3` |
| Repaired `d036026d` | `5E89637F2665DAFA4BAE457D478685EAB370B5C1310EEF6D0368DE3E9819538A` | `A5B8D73FF35C8A153E7555438BF28BBE5EDEBBEB7B72A137E832227BA1928914` | `59FC5BC610BC5F89E3018F80F316EB5CDB585AF9F086D6F661322464621FD68D` |

Each actual stock compiler returned 0 with both streams closed; its positively identified, owned compiler auxiliary required separate cleanup. The independent cached confirmations exited naturally with zero live Job members and matched the earlier frozen bytes for their respective products. These confirmations are neither new compilation nor replays of the applications.

On `75de9cdb`, the selected signed64 checker test genuinely failed with `E_VALUE_LAYOUT`: the pre-layout field allowlist accepted signed `int32`, but omitted signed `int64` even though the layout codec supported it. Test output and Job are retained (stderr SHA-256 `F9628B50130FA8690CD394558B5795F4B046035CA64038309AB94A9339A8C234`; Job `40FFB1EB03EC1F4597ED8765B71F0FA6C07BA141F9A8F3FBF4D77F1429D9E4A2`). The direct repair `d036026d` changes only that signed field allowlist and its diagnostic; neither the fixture nor the layout/ABI changed.

Only the affected Core integration test was rerun on the repaired source. It passed (1/1), verifying distinct signed and unsigned layout identities, the signed 8-byte slot and stride, the bounded two-word value projection, and exact same checked layout in the struct, inline array and nested field cases. The integration test returned 0 with both streams closed and zero live Job members; its compiler's separately identified owned auxiliary cleanup was not natural. Receipt SHA-256 `DCED7456D13AF9B7891F28A6F52218299D592D9C38074BB4B6BD6EFE1E1A272D`. This is not new FFI, serialization, arbitrary value-record or container coverage.

## Healthy Wang programs and the local graph query

Each program used five bounded Jobs: source execution, ABI2 archive build, a cold run with no loose source, self-link of an AMD64 Windows PE, and direct execution of that PE. The three execution routes yielded identical expected output per program. All measured program Jobs exited naturally with code 0, both streams closed and no live Job members.

| Healthy scoped program | Actual stock | Exact stdout bytes per execution route | Receipt SHA-256 |
|---|---|---:|---|
| Streaming CSV over bounded UTF-8 byte windows, with split BOM, supplementary scalar, CRLF and quoted data | `75de9cdb` | 41 | `4E9B9ABF425A974965EFC2D6C708370DA239E5A8299FC2397A86528B4DDD03E7` |
| Checked runtime Bool payload in a native named enum | `75de9cdb` | 24 | `A7F802D76551B9E2F170125A1D551017F630C6B5847458A8ABFD02E8DE1BA6D7` |
| Signed `int64` fields and inline slots, including negative values and both scalar extrema | `d036026d` | 61 | `D091D2403DCF07CA3B38C2538355AE1CDF62E35B8567334E1B2E0784F5FCA5F1` |

The signed64 cold run used ABI2 SHA-256 `A4C2EAB18D28228358EE684F44BC71BB213317C9160548E55E5CD5A23F3BAC59` with no links or required capabilities. The new PE was `F9627D315AE20709AF50BC147B865BBC06A8E24C667919C8E5098F52C3528470`; exact 61-byte stdout SHA-256 `8C9831D78E06235226D6D8043B99C87D67F908CC728E494A3E023B1494585876`. The signed repair did not require replaying the earlier program rows.

One direct `wang package-graph` JSON invocation on the earlier stock yielded exactly 1,344 bytes, with five packages, five modules, four declared edges, distinct identities for duplicate package names and two consumed lock digests. The 19-entry workspace inventory matched before and after, including lock bytes and the absence of new recorded entries. No project was executed or built and no remote package resolution was exercised. Output SHA-256 `E5CD23DEA0C380FD5C90EB6C59C2B3F06EB184EA368A56E6A2959161D3FA61D5`, receipt `AF32DA5FD28B437E0F8755C589491AC496DDEC6AF109599F06BEFEDCA985319B`.

## Scoped Join and AOT checks

The exact Core fresh-main test cancelled an already linked ordinary Join observer without cancelling its peer. It checked once-only terminal retirement, no cancelled observer suffix or ready delivery, peer normal completion, and an empty waiter/work ledger. This was an in-process checked VM test, not another CLI, ABI2 or native Join run. It passed once on the original `75de9cdb` test artifact and was not replayed on the signed repair. Job SHA-256 `3A22427D953A70CBB8749FE1D5970FE04E16DDAC8FD6E17BADEB65F5C5DEAE32`. See [the scoped cancellation record](../openspec/changes/activate-fresh-cli-ordinary-join/cancellation-verification.md).

The single named-enum AOT test ran once from the existing authenticated `75de9cdb` test executable, proving emitted AMD64 COFF for a checked runtime Bool payload. There was no further Cargo invocation or Wang application execution for that structural check. Both selected test processes returned 0 before their deadlines with both streams closed and no live Job members. AOT receipt SHA-256 `765FF47FCB3CAAEB6CF3469CDC620D2E0A2F778ADF7C87763E054218470498C9`.

## Windows Embed SDK and the dedicated spec

Actual packaging of the earlier `75de9cdb` stock matched all 29 declared C entry names across the staged header, DLL and import library. ZIP SHA-256 `FB7A40892FC6FD9A799A8408EB1BC8341B9C0F42F043F3B40293D06387A24E6C`. Actual x64 MSVC produced the C consumer with code 0 and dual EOF. The first compiler Job was **not** natural: unidentified owned members remained at the deadline and were force-reaped, reaching zero. Compiler Job SHA-256 `D6EDE5E6AACD1067AD3CC224A31E71F258ED6AA2C17A20A51C119082E32C9420`.

A separate bounded execution of the already-compiled C binary against its checked package-local DLL returned 0, dual EOF and natural Active0. The caller checked initialization, String/Value handling, release and shutdown. Runtime receipt SHA-256 `F12CAF52AE0648656964230572DA5CAE3FA2EDA0BF6C0C1DFC9312281D3383E6`. No packaging, compilation or DLL build was repeated for this runtime check. This is not a general ABI, .NET, installer or release sign-off.

Only the dedicated `query-local-package-graph` OpenSpec strict check ran; it passed with natural exit. Receipt SHA-256 `3AA313ABAD9B45256A2EF1B209DF9C8DC009F4B3E6B7E800C465E4B6FCABF0F8`. The existing Join spec and the full spec suite were not replayed.
