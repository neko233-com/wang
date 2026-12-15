# W76 Windows x64 local verification

The Windows x64 product source is `2efdd12f5155c1089dd38e00c40d9c226187ac5e` (tree `04f5bdf626bfce89e02a70c2f03bcc8316153eb5`). The later C fixture and evidence commits do not change this product. All checks ran locally on Foshan. No GitHub Actions, whole-repository regression, install, release, or other-platform acceptance was run.

## Product build

One offline, locked Cargo build compiled `wang-cli`, `wang-host`, and `wang-embed` with two jobs. Its process exited 0, with both streams at EOF and Cargo reporting success. One unidentified descendant in that same Windows Job had to be reaped after the grace period. The exact command on the same warm output then confirmed the artifacts naturally, with the selected units all supplied from the cache and matching real output and dependency evidence. The first cleanup is not presented as a natural exit. The sealed producer receipt hashes to `124CB9A49EFECD22713E568B1E7B2A01164617289A4AC81F89266C05812B2F0F`; the verified CLI SHA-256 is `05627CF6624D1EB3C245D84D87B0E0EF906DF11806414FAF53CDCFF2B64D95FF`.

## Healthy Windows consumers

Each Wang program passed five bounded Jobs: source VM, build-lib, a new ABI 2 run with no source file or manifest, an ordinary no-plugins Win64 self-link, and direct execution of the resulting AMD64 PE. All five jobs for each program exited naturally with both streams closed and zero remaining Job members. Source VM, cold ABI 2, and PE output bytes were identical within each case.

| Fixture | Exact stdout | Result receipt SHA-256 |
|---|---:|---|
| Two signed Range scopes, one inner Result site | 27 bytes | `22831373508285D79D80D78CCA8C7FA11C107C448E88D5AF3B0319A25B32B0E7` |
| Checked signed SIMD prefix reads and writes | 105 bytes | `B6C398257AD0160302850ADD4E4E2DCF7B79EABBC209CCDBABAC6D518701A44D` |
| Writable and missing literal reflected fields; operand order retained | 27 bytes | `AA0831F12E294D0EC4FF2CD34AFE0A2B1045EFB36777F555E944BB6424A6787D` |

A separate ordinary C11 caller was built by MSVC against the same product's actual `wang_embed.dll.lib` and matching header. Its Win64 PE imports six named functions directly from `wang_embed.dll`, not `wang_host.dll`. The compiler exited 0 and produced the verified PE before its Job required an unidentified descendant to be reaped. Without recompiling it, the PE ran once and exited 0 naturally with both streams closed and zero remaining Job members. Stdout was 75 exact CRLF bytes: `embed package ceiling: minstd=48271; flags refused; state=12; callbacks=2`. The ungranted ordinary package import was rejected during checked preparation; it was never executed. C run receipt SHA-256: `ACD00DA3B291FF55787DD2BD10B1F46D1075D109B69A7B3C5B5734655140FD0B`.

## Targeted structural tests and local specifications

The accepted targeted total is 12: two nested-Range proof/boundary cases, one nested-Range CLIF cleanup case, the Win64 computed-field compile refusal, one SIMD AOT structure case plus three Core SIMD cases, the supplied-entry Core case, and three checked Embed integration cases. The first AOT test job was natural but returned 101 with four passes and one assertion failure: a row owner was carried through an SSA block parameter rather than retaining its allocator's literal SSA value. The test-only repair follows every reachable matching predecessor back to the same allocation inside its dominating iteration, retaining exact release count/order and the replaced root. The single repaired proof then passed; the four earlier passing AOT cases were not rerun. Original failing stdout SHA-256: F71814A0725CF998BD5E8D29CC8CB8B2037DE10CBAD3DDFD9D77032F78E47F59. Pending-three-harness result index SHA-256 (7 passing tests): A3D0144867E04C20DC1818E246E1FD473972F3C2982B487A5505623CC952CBDA. Repaired one-test receipt SHA-256: 8D8A40B294F277C984773F81EC86A001563130C2090715D0FE33716BEB86B658.

Three dedicated OpenSpec changes and their three canonical specs passed individual strict validation with bounded Jobs and natural cleanup. This covered ownership memory, type system/generics, and module gating; it was not a whole-spec run. Strict result index SHA-256: `1B1FA60B3F210FAA5C62232339099D91F604C52E541C62146B38E216DD316017`.

## Boundaries

This evidence does not establish runtime cancellation behavior for general nested loops, complete reflection parity, wider SIMD, unrestricted embedded loading, a distributable Windows SDK, production signoff, or support on another OS. The checked embed limit is an explicit nonempty opt-in; default and legacy entry points remain unchanged. Computed Win64 field writes are rejected rather than silently dropping the name expression; VM behavior remains unchanged.
