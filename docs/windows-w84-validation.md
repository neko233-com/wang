# W84 Windows x64 local verification

Frozen candidate: `c04a822c45b9bcd2d6080b3d0636164848f72ea4` (tree `619796e842577999819aecf62e9d3fdaee9f4ed2`) on Foshan. Six independent changes shared one Windows stock. These are targeted checks, not Windows production signoff. No full regression, actual MSI installation, other platforms or GitHub Actions.

## Frozen stock

The single locked and offline CLI/Host/Embed build used two Cargo jobs. Cargo returned 0 and both streams closed. The sole positively identified compiler helper remaining in that Job was reaped separately; the original build was not natural. The independent confirmation exited naturally, observed all five authentic fresh artifact events, and matched the frozen artifacts byte for byte. Original receipt SHA-256 `A254245A5F411C788AEF86BF3C97FB9382AC68933C5C1D0E161F9CB31054E932`; natural confirmation receipt `5C6645478435B6926943807396ED58FF61C926AAC7325A9D4F73DBD1C704421A`.

## Scoped Rust and actual Win64 rebuild

One scoped locked, offline Cargo build prepared the actual Core, AOT, and CLI test binaries using two Cargo jobs. The compiler returned 0 with both streams closed. The single known owned compiler helper was reaped separately. Exactly six Rust cases passed (3 Core, 2 AOT, 1 CLI).

The real Core Job passed 3/3. Its Task fixture printed two expected markers before a standalone libtest `ok`. The original private result wrapper had expected an inline `ok`; it stopped before launching AOT or CLI. The original raw receipts were preserved (wrapper rejection SHA-256 `5F8D3769D0FD18A97DC0A8BDEFBC348C5D7F0CC7285B8EE9AE45202D94CF1AC2`). The separate scoped continuation verified the frozen compiler outputs and original Core names/output, then ran only the two pending AOT checks and the one CLI check. Neither Cargo nor the Core tests ran again. All three test processes returned naturally, with both streams closed, empty stderr and zero final Job members. Continuation receipt SHA-256 `EA58D21E4B0E1F4C476C5F7F148A6BB63B5645BC8A1B33DCE6FBAC3BA604B04C`.

Core source and reopened ABI 2 in-process both observed the exact producer-only Task record weak witness reaching zero strong owners and disappearing from its registry, while a bound alias still saw normal completion. Argument/admission refusal ordering is static review only. The packed and Pow tests exercised the precise checked identities and ordinary native code paths. The CLI rebuild test drove four requests: real initial Win64 link, unchanged checked-build reuse and byte-identical output, real new link after an owned reachable edit, and an ordinary type error before any fourth link with the previous owned files and timestamps unchanged. It used the same ordinary native path with no external linker and never ran the produced PE.

## Scope-matched ordinary programs

Three new ordinary programs matched the exact raw stdout oracle in the source VM, a fresh isolated ABI 2 archive without the original project files, and a separately launched real default Windows x64 PE. The archive and linking steps were separately verified. The ordinary Task fixture was deliberately VM-only: it ran in the source and isolated ABI 2 routes and no native image was built.

| Program | Exact stdout bytes in each tested route | Receipt SHA-256 |
|---|---:|---|
| Packed signed and unsigned owners and views, same-type transfer, and safe unrelated reallocation | 107 | `21F5B30B05560F6E6862560E95FA7799AD78943575C4AC07169E9F76A7C00D8F` |
| Dynamic binary64 Pow special cases, integral dyads, and evaluation order | 106 | `62CB3BDD226502E437472ABC009710301BF316294B2759F596CB750B2790E286` |
| Seeded tile arena: all 10,000 records and both ordered-input/boundary diagnostic lines | 197,337 | `1A001B9E2F00F52A0075874A5A285262E597A81931F03AC6CFDDB23AA72A9A20` |
| Ordinary retained Task alias after unobserved launch (VM and isolated ABI 2 only) | 41 | `9F393E9E98EA28815D57618E634BFCC31A4C9E3133C72727CC656A6E814A29EB` |

The replay found the first difference at frame 5,000 after swapping two legal inputs at that same tick. It compared every full word against an independent oracle, not a digest or just the final state. The Task app shows the normal bound alias remains joinable; reclamation was observed in the selected Core test, not inferred from CLI output.

## Managed record save and resume

The managed wrapper exported owned WNGR1 bytes through the existing native API. The writer was disposed, a fresh engine started with deliberately different state, and the saved bytes were imported as a detached owning record. The recovered fields included UTF-8 and an embedded NUL. The new engine retained its own values, then the imported record and new engine were released. Installed Windows x64 Roslyn and hosted .NET 11 each exited 0 naturally, with both raw streams closed and no remaining Job member. The expected marker was `WANG_DOTNET_PORTABLE_RECORD_SAVE_RESUME_OK` with empty stderr. Receipt SHA-256 `C659A956142F50209BEC41CA9B2E3FA8D4FC37DA2119686326FA14B8782CB81F`. This is not a disk-persistence, standalone SDK, hot reload, Unity, mobile or installer proof.

## OpenSpec

Only the new checked Win64 rebuild and signed/unsigned packed-lane changes passed scoped local strict validation. Both real jobs exited 0 naturally, with empty stderr, dual EOF and no remaining member. Result SHA-256 `CCFBABDB7E8E3FDB5D7E1B033FDCEB22E4E0A7AE19A0754FB6D30D61D5C2D62C`. No canonical or repository-wide validation.

## Still open

The worker case does not reclaim ordinary observed handles, prove linked children or native worker teardown, or complete the general Task contract. The rebuild is local to one bounded session and is neither an affected-function rebuild nor a transactional two-file publish. Packed integers are the closed fixed-width scalar family, not arbitrary records or async borrows. The exact Pow classifier leaves the general finite non-dyadic fallback unchanged. The replay is bounded and explicit, not an ambient clock, scheduler, floating-point or cross-platform determinism claim.
