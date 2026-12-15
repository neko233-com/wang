# Verification: exclusive packed binary32 write windows on Windows

## Exact sources and gates

- Private source `f822db7e56193f902e2a04ec71ca335cc6c33c83`, tree `6b6ed2f18f024435387cb30e58c2b015c818e1a2`: one Foshan x64 core group, `cargo test --locked --offline -j2 -p wang-core --lib -- ir::packed_read::tests:: --test-threads=1`. **6 passed**, zero failed, 157 filtered. Three shared read/range tests plus three writable-window tests covered the owner/mode matrix, exact binding and operand provenance, and inert checker-only rejection. No rejected Wang program ran.
- Combined product source `8e601d37d704f4800e6c97424692ef7dd8d886e6`, tree `e7f803442fefa37fde3a53763d6cbe94431a379a`: the checked span, interpreter, lowering and [fixture](../../../tests/fixtures/packed-float32-write-span.wang) inputs match the original lane. One default locked/offline CLI build provided the frozen executable for all Windows consumers; actual Cargo Core, AOT and CLI units each reported `fresh=false`, and the real aggregate dependency file was newly generated. The same executable embedded the four checked AMD64 runtime objects and exact Wang CLI source.
- **7/7** scoped consumer jobs using that executable: format check, source VM, ABI 2 packaging, default native self-link with plugins disabled, source-free cold ABI 2 VM, independent standalone Win64 execution, and strict `add-exclusive-packed-write-spans` validation. The current change was valid. Canonical `foundation` strict was intentionally deferred to the combined documentation gate to avoid duplication; it is not part of this receipt.

## Observable result

The source VM, cold ABI 2 and real PE each matched the independently derived [22-line oracle](validation.md) byte-for-byte: **108 ASCII bytes including LF**, SHA-256 `A1F1231D9F48791BB37ADE240593D729EF0C5ECDC1880AA1E011A585BA32CFB6`. The fixture SHA-256 is `E8F9C31814197A2F55EF04743B1CF3C388875F91C6EFD565A43C24C03C86B884`.

The nonzero-offset span replaced three float32 lanes with negative zero, minimum positive subnormal and the existing canonical NaN, leaving both outside sentinels unchanged. An empty end window returned zero length. Bounds and each Set index/value evaluated once left to right, proven by the numbered trace. A separate synchronous function wrote its own private list and returned early. The main list grew only after lexical exit (capacity 5 to 10); two loop iterations demonstrated continue and break without retaining the write loan. A following read window saw the committed value and retained its normal owner-read rules.

| Exact artifact | Size | SHA-256 |
| --- | ---: | --- |
| Source-free `app.wanglib` | 2,767 | `F599E47E2B012231997DEFCB9008293B787D3F47E4ECA39D93FE50465FB979C3` |
| Standalone AMD64 PE32+ `main.exe` | 25,088 | `6B4D677852F24AFA425B7928C2CE82AA8ADC74C1DC72A42B61D9010483EFBE9C` |
| Native `wang.pack.json` | 2,198 | `6486C306BD2D1ED3749A80AADCEF172C914DE8796207438BADD1274185E60F8F` |
| Frozen default CLI `wang.exe` | | `2ACA4AA815F7C773CCF3DB224D48A1C8EDAC8947533EFDA8C25409C31DD15038` |
| Actual Core unit dependency | | `FD182DA1A65CB7CBD437A9DE446DF73FDC01C9FC59D19996DF1607B66FAC7EFC` |
| Actual AOT unit dependency | | `EA56069B4A4E0141FE34DE7BFD2091B4A0F71C3CC5581149FA74D9410F2EDF87` |
| Actual CLI unit dependency | | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| Verified aggregate CLI `wang.d` | | `AF4531BE7938B545DD13CB2274E11BCB742060DE476F8CAB5FA8FE63D95BC4E6` |

The ABI 2 archive contains one identical source module, zero package links, and only the required Bytes/List capabilities. The loose source was removed and the cold directory held only the archive with a new app home. The PE ran from a separate clean directory without the CLI executing it as Wang source.

## Evidence and limits

The core Cargo job (PID 68048), shared build (PID 62536), and all seven consumers were enrolled before execution, exited with code zero, delivered both raw streams to EOF, and reached Active=0 without forced cleanup. The core receipt index SHA-256 is `B9E8918C5AF4EB316A3F744AA152051522587ACB79F9A5594292C05DB9B80769`. The build producer receipt is `AC3E736B2314FC4081D68B124ABA9D1F3338675C7A1B7A9C2FCEB6D89443E8CA`, its job record `04482CB96751ADD968827844C2528AAEF1308BC04B46B7A6FCC46273EB9A4A3F`. The 54-item consumer index is `8C152B3639E468827B2A04766E051EFA97C8B77DEAB66E66F6E93EA46EE57B15`, the functional receipt `3326E66F5FF1E5F0F01BC0624219CBD8025C9606AA35803990CFE24C942CEC3C`.

This proves a checked local write window for at most one owned `PackedList<float32>` per admitted function, accepting another independently invoked function's local owner. Preflight rejects generic, escaping, raw, boxed, async and ABI view use; the tests did not run invalid-source or out-of-bounds programs. No general borrow model, simultaneously owned lists in one function, other element/storage layouts, cross-call loans, allocator budget, operating-system memory or performance guarantee, non-Windows support or full-suite completion is claimed.
