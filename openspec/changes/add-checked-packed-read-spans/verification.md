# Verification: lexical packed float32 read spans (Windows x64)

## Exact tested inputs

The standalone source is `09dffa74edb5f917a3855beadf56ebef2d1b64b5`,
tree `a092fd8b2669c369cc037f80df0b8a27a3923eac`. The actual combined CLI
and consumer used `0d17958ffe598b70983469306fdb7e84fae54fcc`,
tree `87daca2a45c8d884a4d09bb2263bf83126e7d055`, based on published
`e714fbeccbc5b17ae35c4e18fb9e6df691d00416`. The fixture
`tests/fixtures/packed-float32-read-span.wang` retained its exact
SHA-256 `AFC042732403D3489BF3CB353ED05800CCE5149A136CBDC4714EF66A83CBB47A`.
The [original plan](validation.md) was not changed.

## Core proof and shared build

The only standalone Cargo command selected
`cargo test --locked --offline -j2 -p wang-core --lib -- packed_read_ --test-threads=1`.
Three selected tests passed; 152 were filtered out. They covered exact
nested checked IR/owner identity, static same-owner write and escape refusal,
and bounded signed range/relative-index arithmetic. Rejected code was only
checked, never executed. PID 121480 exited 0 after 59.900 seconds, with both
EOFs, natural active count zero and no forced cleanup. The actual unit
image is `A1099FCD5AEC0E204A9F4B283A270A986AA0FFBF67CEE42FF9CA42C8C959DF3E`,
its dependency file `E3959A1AB346AF93BD66D3F314C39885F14C4D6F68A2C49AEE5B61D16216988B`,
and the 11-entry receipt index
`552C199CE911D0882A83372C8C3EF0C36E8FB399CDFC29D12FE5CC1B5136E173`.

The first combined build at `d64f64e660339fa2eac939101c3f7bca7ddd2d12`
failed with three Cranelift immediate argument type errors in the separate
Pow source; it emitted no new CLI. Its preserved raw stderr SHA-256 is
`1585A85AFDE7C1919501B10C02F4C10845E51A1365279D4D40DD9D69BDA15CDC`,
raw stdout `B43176076D5D4C7BB934E166CB2B219B4EC8A7407BEF44C407CD7EA681FE3131`,
and job receipt `72384B92921AA6137526CD5E540F67536F7448CD2B7E7148142B922B42A25497`.
The only approved fix changed those argument types, not PackedRead or N7.
The repaired default CLI succeeded once (PID 10540, 8.784 seconds, exit 0,
both EOFs, natural active count zero). It reused the separately verified
same-source Core result from the earlier build, rebuilt AOT and CLI, and
emitted a fresh aggregate dependency file. No runtime object was regenerated.

| Exact repaired producer input or output | SHA-256 |
| --- | --- |
| Input manifest | `A12AA52179870E7DD9634B6EE616695FDAA1C634BA4F4715F4CCE8890B23E94C` |
| `wang.exe` | `256C189696120D0169E84DA73FD7AF74C2C0F996A1C08B80E474525803C8B93D` |
| Fresh aggregate `wang.d` | `EF9B66587141D7B66993AD099802A35ADEBCE7455848FF04E0F3BA4D755A7B05` |
| Actual core unit `.d` | `A17F452EBD93AE03248D5F56BB2125243DD9CD54ACF5B7360B8D78601D4F2DA7` |
| Actual AOT unit `.d` | `7618575241A2F2C28DB36E884059E5DC811820DDF41119A30D9977D4CD8C6687` |
| Actual CLI unit `.d` | `ECDD751832559668AED6CA2158DFC885F947381E5E0481387BDE357CD694B2A2` |
| Producer receipt | `FC1BA13FF7BE08A92DB8A6D83147390172549BA3D6552A44585AF8A9E78B0C0A` |

## Actual consumer results

Eight independent before-execution jobs ran once each: one fixture format
check, source VM, package, self-link, cold ABI 2 run, direct execution of the
actual Win64 PE, and two scoped OpenSpec strict validations. All eight
returned 0 with both EOFs, a reaped root, final Active=0 and no forced
stop. Both validations reported valid. Source VM, cold and standalone PE
each produced 16 LF-terminated lines and 87 bytes matching the independent
binary32 oracle. Tests observed a nonzero offset, an empty span at the logical
end, distinct scalar copies, signed zero, subnormal and the existing numeric
NaN. An independent function kept its own private list. Bound arguments ran
once in order; continue and break ended their iteration scopes; an alias set
a value and successfully grew the owner from 8 to 16 after the earlier loan
ended. The cold directory contained only the archive, whose one exact source
module required Bytes and List and had no package link. The self-linked output
was a real AMD64 PE32+ run without using the archive or project source.

The original outer consumer wrapper exited 1 **after** all eight jobs:
its final tally incorrectly required the instantaneous `at_exit` telemetry
to be zero. For the PE, PID 71224 had `at_exit=1`, then naturally
`before_cleanup=0` and final `active=0`, with both EOFs, reaped root and
`ownedStop=False`. The raw `.result` SHA-256 is
`80BE82AAF44651F61282294925D10CB63D79C5FFEBEA6AA3AEA674778D9D1742`;
the paired `.cleanup` is
`DF48073E6C0C4A1652972BA448F402742B6F3D278A9C411D322957C253563424`.
The later audit used the original files and owned PID/creation pairs, changed
no logs, and ran nothing again. It distinguishes the initial wrapper assertion
from the measured process and feature results.

| Measured consumer or audit record | SHA-256 |
| --- | --- |
| Equal stdout in three modes | `1AC82A6B91FEEBAD66933E7C8B0B236CAD74959C12344A57812C189120C1909B` |
| Actual cold ABI 2 archive | `1D8421E27CACAF8B071CF9BB96DF88CF3B6F86AA71706D816590BDC9C9EB83DB` |
| Actual Win64 PE | `5A290132DE1623705E2EF030231A30047C775CB1565D48091E1475CBF1D0FBF4` |
| PE pack manifest | `75AEEC51AC9446905AFC528C847BC54601AE84D1638EB079EC7F00C1EAED7FE6` |
| Independent 59-entry raw hash index | `02AD15C75C285C977ECC57725174CCD07FE280AA71AC07EE7D6CEE312A31507D` |
| Independent audit `summary.json` | `0AAB382B466D07E5ECADCA03CF56879031972D6A63ECE93013E8B97096DDB442` |

The observed support is limited to immutable lexical float32 spans over the
checked local packed owner. It does not certify writable or escaping views,
borrowed parameters, async, other element types, generalized no allocation,
ordinary List layout, or another platform.
