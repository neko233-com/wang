# Checked write windows: Windows x64 verification

Measured source `86db3871c6e6afad308e4b90fc2d4566f8693b58`, tree
`b620e91cad27e6e924db490bbff1d2064dc1ec5f`. The shared CLI was built once
from this tree. The consumer gate did not build a compiler or runtime. The
earlier preparation name `view-app-0fd85df448` was retained; the receipt
and command pins identify the **measured** commit above. Only an unrelated
stride test changed between the original preparation and this run.

## Consumer gate: 9/9 expected outcomes

The positive package was `write-window` v0.1.0 with one module,
`src/main.wang`, an exact copy of [the Wang fixture](../../../tests/scoped-write-window.test.wang).
Each command had a separate scratch home and a 15-second pre-enrolled
Windows Job. The negative input was in a separate check-only directory.

| Operation | Exit | Observation |
| --- | ---: | --- |
| `wang format --check probe/src/main.wang` | 0 | One file checked, zero formatted. |
| `wang check --ownership probe` | 0 | Single-owner analysis passed: one module, six functions, zero structs. |
| `wang check --json reject.wang` | 1 | Expected checker refusal, no execution. See below. |
| `wang run probe` | 0 | Source assertions passed. |
| `wang build-lib probe -o app.wanglib` | 0 | WANGLIB format 1, ABI 2, exactly the one original source. |
| `wang build probe --no-plugins -o native` | 0 | Self-linked AMD64 PE32+, bin-aot, plugins off, zero appended bytes. |
| `wang run app.wanglib` | 0 | Cold load in a fresh directory with only the archive. |
| `write-window.exe` | 0 | Fresh directory with only the executable. |
| `openspec validate add-checked-write-window --strict` | 0 | This change was valid. |

The temporary source and manifest were renamed out of use before staging
the cold consumers. All three successful executions wrote exactly
`write window passed\n` to stdout. Only the cold run wrote stderr:
`[wanglib] installed write-window v0.1.0 (1 module(s), entry src/main.wang)\n`.

The two bound calls append digits 1 then 2 to a trace, which must equal 12.
For `ABCDE`, the writer on [1,4) returns 136, leaves [65,67,67,69,69],
and a subsequent scoped reader sees 67. The empty tail returns zero.
A copied slice stays unchanged after owner mutation. A raw alias keeps
[27,0] on the old backing; **only after a fresh rebind** to `JK` does the
new loan write [75,77] and return 152.

The checker-only refusal used this exact LF source:

```wang
fn patch(var w: memview) -> int32 {
    let retained = w;
    return 0;
}
fn main() {
    let owner = b"x";
    let alias = owner.View();
    Bytes.WithWriteWindow(owner, 0, 1, patch);
}
```

The `wang-check/1` response had `ok:false` and exactly three errors:
`E_BORROW_ESCAPE` and `E_WRITE_WINDOW_WRITER` on `w` at UTF-8 bytes [55,56);
`E_WRITE_WINDOW_OWNER` on `owner` at [164,169). No negative source was
run, archived or linked. Separately, the shared Rust group passed all six
`scoped_write_window` tests, including imported identity, owner exposure,
dead branches, ordinary invocation restrictions and the owning-record
worker edge. Those six are not counted again in the nine jobs above.

All nine roots exited and were reaped with both stream EOFs. Six jobs
still reported one active process at the immediate exit sample; all nine
reached zero before cleanup. No forced termination or repeat was needed.

## Reproducibility pins (SHA-256)

| Item | Digest |
| --- | --- |
| Wang source | `EC7226BCB34DD8C077B335A66D29F435408D8FB732320B371FB6F91E53B16672` |
| Manifest | `B144C59A19FBC0965583C433F292F51805521D1966AD186A44DDAD4FDD3C4DE5` |
| Check-only source | `5528B38E1D2933AC14A772518424F052756DE6F889C7F89A0219330816D6C01E` |
| Shared wang.exe | `FFE7B3AE835135F95614E88911087B3A546EB31D1AAB6F018F4101654E8EACC4` |
| Matching wang.d | `15FD43DABC6D302267FF6A4E63888D14C38BE2DB069E9178369542CE61FF7F03` |
| Embedded runtime-types object | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| Unchanged bytes_runtime.inc | `EE5CB42CE7E32CE04DFD6FC5813B8EF173752EE67017CCF9BAF59CEC5B891B9B` |
| app.wanglib | `FD984589430D62264D6C39F2EBE17F91AA222484CD739EFEC761419B2545DD28` |
| write-window.exe | `841087A6994344A8F78E71B1A52F8B03E286F14A0EDAA72E9CA0D2983FF2F521` |
| wang.pack.json | `9460DA5C68ABA3275B3EF7C4207D183D1C2E25F33EBA8840B1A1B855C18FF4EB` |
| Each program stdout | `B0C40C034776A00C0FF9739675830AFD2890A064A71C77D3C5B917CF506576C2` |
| Gate | `48303693DF8B8A12404767F7B458E1058054388771A5669F56036EB5DE7982EF` |
| inputs.json | `A6B9F210AFDC059BD5D7A179FE6B0DD7989D0A5BF3898C22DE9F72884FBA0EB9` |
| artifacts.json | `6829F3DFB804FC0486FC97214045526FC7CA5B3C73AEC50C89056DC3FD9DEE57` |
| receipt.json | `59ECDAFBC146BD0D14421338E3D87A86A7530118C93B2C9A67311315E01F8DF8` |

## Boundary

Invalid ranges were **not executed**. The pre-entry range check is
source evidence: VM uses the existing `read_window_view`; native lowering
uses the same op 12 caller-stack descriptor and checks the failure path
before dispatch. That opcode still rejects negative, reversed, over-end
or over-int32-length ranges with `read window range out of bounds`.
The C implementation and ABI are unchanged. This result covers one
synchronous non-escaping byte-window operation, not generic spans, resize,
raw-view lifetime enforcement, transactional rollback, memory-allocation
counts or any other platform.
