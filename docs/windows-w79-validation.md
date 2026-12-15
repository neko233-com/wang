# W79 Windows x64 local verification

Frozen product candidate: `8406b5a9343f08230905d65f988a6b85fb7a0405` (tree `321de4051490ad8ad2c918f9cf7bf39d056080e3`) on Foshan. These are only targeted Windows results. They do not sign off Windows production, installer, full regression or other platforms. GitHub Actions was not used. Ordinary Join activation remains separate.

## One stock build and seven Rust tests

One locked, offline Windows build produced the CLI, Host and Embed. The compiler's root returned 0 and drained both streams; one positively identified held compiler helper from its own Job was reaped. This is forced cleanup, not a natural build. One separate all-fresh Cargo confirmation returned 0 naturally, proved all five actual artifact roles were reused and verified that their frozen output bytes had not changed. Original SHA-256 `4DCD3DCF68A25D0AC15F14355FFF9501F42F4F5532DCC173289034FD32C9593B`; natural confirmation `91690B427E8EDE3F67D2AA0E43CA68A9A28A7CD98F3DB921FB3B611898F0F7FB`.

All three scoped Rust harnesses exited naturally with both streams drained and no remaining Job members. Core 4: named hot-function owner, signature and checked reference identity; two checked cold Boolean-match cases; resolved, typed SIMD memory reads and writes in ownership checking. AOT 2: qualify two exact checked same-project file aliases, and leave package edges on the original path. Embed 1: linked public C ABI 2 calls preserve the selected named predicate over actual module reordering and bind its new body without reselection. This is not a separately compiled DLL consumer. The selected test-build compiler's own known auxiliary cleanup is reported separately. Test index SHA-256 `90AF62B90F7A621AA10A17C69974AC22F3EDCEC901011F96D43708121A4484AE`.

## Healthy Wang programs

Each result below compares the same fixture in source VM, an isolated cold directory containing the verified ABI 2 archive without source, and a directly executed fresh Win64 PE without plugin links. The cases' raw output and archive manifests are separately checked.

| Fixture | Exact output bytes | Receipt SHA-256 |
|---|---:|---|
| Same-named calls from two explicit same-project file imports, checked branch and argument order | 26 | `65CACCC043BA5FF1D95C47619EC50E5EFEB637D6CE2040B3854D7BB43D8F9DEB` |
| Fixed decimal rounding and recoverable results | 156 | `59B4567272A98421A40594F7BCEE0DD9A0DCD36C325FF5EF0714F48FBC2E2A2E` |
| Checked Boolean match during cold root initialization | 11 | `33EB7BC7C69BA9C1D952039F375F8EA6FC9B9ABE50A88FDBD9088BF0CEC7ACDF` |
| Zero-payload-copy framing inspection with numeric offsets | 21 | `7D8CF4CDE1D8F420A3F94CA231A7C32546C54823CD1C1FD6455BCC43BCECBF6C` |

Checked direct-file call lowering qualifies only the exact synchronous scalar call and local file alias. Packages, plugins and unproved targets stay on the prior path. The cold root proof accounts for a Boolean subject once and only the selected unguarded checked arm; it is not general match or initialization signoff. The framing inspector returns scalar offsets without reading or copying payload or retaining the buffer; normal result allocation is not ruled out. Framing archives include the checked whole `binary` import's `Simd` requirement, not an extra package link or proof that a SIMD operation ran. Decimal uses fixed-digit rounding with all eight modes and recoverable result data; general division and the legacy rounding API remain distinct. The focused fixture does not cover the million-place scale boundary or allocation exhaustion.

## Direct CLI diagnostics

Four same-stock CLI controls verified mixed-workspace JSONL, the same error in single-project JSONL, unchanged default text reporting, and unlocated workspace discovery failure. All four intentionally returned the existing error exit code. JSONL kept the nine existing fields and the Unicode/CRLF source span (line 2 columns 47–49), continued checking later members, added only the member note to the workspace case, and emitted no unstructured error footer. The dedicated Rust integration target was not run; these are direct CLI assertions. Workspace receipt SHA-256 `CC08A62892BAC0DA96E78C3699613BCD8A73C91A53DF7969924D9AD3938656EE`; workspace and decimal job index `96EFE28FE610C89027DCEB84085303CF5C84549E1060CCD6AE767BC30740848D`.

## Dedicated OpenSpec

The three individual local strict checks passed: named hot function rebinding, fixed decimal rounding, and workspace JSONL. No full or canonical spec run. Result index SHA-256 `7620E6DA933ED7E910A2572457FFF1499049540BD9E00C62EBDC7FF4915C8E50`.
