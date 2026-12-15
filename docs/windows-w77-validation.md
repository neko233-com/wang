# W77 Windows x64 local verification

The frozen product source is `82c7098fad92bdb9def5f9bc4d3a5cf3631a1672` (tree `af8d0dda74690887d0128205ca54c082cb62fbdb`). These are targeted Foshan checks, not Windows production signoff. No full repository suite, GitHub Actions, installer, release, or other-platform verification ran.

## One compiler and 17 scoped tests

The offline locked Cargo build produced the CLI, Host, and Embed from that source. Cargo exited 0 with both streams closed. The sole continuing member of its owned Job was the exact pinned MSVC VCTIP helper; only that held process was stopped, and the Job reached zero. The first build remains recorded as forced, not natural. The same command subsequently finished naturally, using only authentic fresh-from-cache Cargo units; the frozen binaries and real dependency file bytes match the first build. The first stock receipt SHA-256 is `098A774400E17BB549FF81740EBD81826FCDD95B2030E93228314A813AFE3052`; the natural confirmation receipt is `F2551537AB34CF37F27A42BD8D637F2D9D3DF85ED62159338A6ABAD14A83F612`.

One separate scoped Cargo compilation emitted all four libtest executables. Its compiler succeeded, but its owned VCTIP helper was also reaped. The four exact harnesses then ran independently using those existing executables, without re-running Cargo. All 17 passed: 10 Core cases (six experimental Join, three nonblocking Channel ownership, one UTF-8 memory check), one SIMD AOT structural case, and the two three-case Core integration groups. Each actual test Job exited naturally with both streams at EOF and zero owned processes remaining. Test receipt SHA-256: `0BA7E3BF4EB61E6304F36640520C0EAA8476145F1232347DBF9E2B610C824CD9`.

Join uses the original Task, ticket and ownership across parking and the suffix. Both fresh entry witnesses, source and genuinely archive-only ABI 2, use a test-only opt-in after the existing admission check. The close-after-ready case checks that a queued suffix does not run after root close and that retirement waits for the original handoff. This does not enable Join parking by default or claim native/watch/host behavior.

## Finite Wang fixtures

For each accepted application, the frozen CLI ran the ordinary source, created an ABI 2 archive, ran it without the source or manifest, produced a stock no-plugins Win64 image, and executed that AMD64 PE. Recorded application jobs exited naturally, with both streams at EOF and zero owned members. Within each fixture, the source, source-free archive and PE produced the exact same raw output.

| Fixture | Output | Receipt SHA-256 |
|---|---:|---|
| Nonblocking Channel FIFO, payload zero and eager fallback | 24 B | `E3CABE8F7785B84B0113E3CF3EB01F3786296F69C391F1B27FFE95F9EBB4CC69` |
| Signed SIMD lanes widened before summing | 38 B | `5A520E78B8777468CAB8328AACDDEA37EFA181D3EA89D05A9267397112716A9C` |
| UTF-8 snapshot of the exact logical window | 97 B | `D2B6F64DF15BA156CD6C7EF31104F567D7877F0F4A19DB97B8CCC452853AF4AA` |
| Owned snapshot remains stable after fresh local growth | 16 B | `851034DF901E87F1917029477B9664445A049269DFB43BF3AB3AE5CBFC98438A` |
| YAML order report with space and tab after the dash | 87 B | `25533D14DFA0EA9B987CD9C6BD545B19FA63BF8760D45754B1475B7598D47EC9` |

The healthy Channel program checks the visible result, FIFO and eager fallback, not Win64 native close-race timing. The three Windows VM ownership tests separately check close-first and commit-first behavior. No existing blocking behavior or entire canonical specification is revalidated here.

## Windows x64 offline C SDK

The bounded synthetic fixture passed 10 checks, including refusal of invalid input or output replacement. Its receipt SHA-256 is `AF7E3A7A12641C87E35B97C07568A089F62D29D32ECD942CC7FEBD5A719F5669`. Two independent natural packaging jobs on the actual W77 products produced byte-identical 14,191,183-byte ZIPs: `B261A5FD9B88626AA75BFFB125FFA08EFAE1054023AE4D0E644F88DCA01BA14D`. The fixed extracted DLL, import library, matching header, MIT license and manifest were verified. Actual packaging receipt SHA-256: `B6110BD1396AC30C781E02DB8595A4B7096285BEC6FF0831440CA5B6467617B5`.

The independent C fixture was compiled directly against the extracted header and absolute extracted import library. The original compiler exited 0, emitted the verified PE and OBJ, and closed both streams; an unidentified owned descendant was then reaped, so that compile is not recorded as natural. The original PE, verified to import all six expected direct interfaces from the extracted `wang_embed.dll`, ran without a relink. Its single independent execution finished naturally with exit 0, both streams at EOF and no remaining Job members. Stdout was the same 75 CRLF bytes: `embed package ceiling: minstd=48271; flags refused; state=12; callbacks=2`. Consumer receipt SHA-256: `AF18F8286306C0EA02475557A83C163BA6EA51B8167B89017F4D714D9721F0F6`. This does not install or publish the SDK.

## Dedicated strict validation

Five individual OpenSpec changes passed locally: YAML sequence separators, offline C SDK, nonblocking Channel delivery, UTF-8 byte windows, and signed wide SIMD reduction. There was no whole-spec or canonical-spec run. Receipt index SHA-256: `F72657DA6D8808DE1CECDCA73D5AD4E959D3EC02C13A66103B98CD36638AE721`. Canonical Channel adoption and separate Windows guest MSI lifecycle remain open.
