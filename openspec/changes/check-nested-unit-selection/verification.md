## Source-only checks

Run `pwsh -NoProfile -File ./openspec/changes/check-nested-unit-selection/verify-source.ps1` to compare the two control files to the isolated conversions. With `WANG_P01_TYPED_ASYNC=1`, the directed checker filter is `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_select_nested`. Repeat the public positive check with the dialect unset to verify refusal.

| Form | Slots by PC | Packed targets | Packed edges | Outgoing masks |
| --- | --- | --- | --- | --- |
| Retained | 0,1,2,0,2,2,0,0 | 0x70a24 | 0x0080404010100c22 | 7,63,63,63,7,7,71,71 |
| Four tasks | 0,1,2,0,3,2,0 | 0xf0b24 | 0x0000404010100c22 | 1,7,7,7,1,1,1 |

The retained frame owns only one Arc spill at index 1. The root and arm integer values have independent initializers at slots 2 and 4. The lexical float uses slot 5. Bit 6 is a final root flag. The three same-named integer definitions are read in lexical order 0,0,1,2,1,1,1,0,0 across the source paths (not a single run). Four-task mode keeps an outer bool and two lexical scalars: bool and int32.

## Bounded execution

Use the corresponding compiler/runtime pair for source VM, source-absent cold archive and self-linked Win64 PE. For the retained fixture require the original stdout sequence by invocation: 10/20/1105/5/105/5; 10/20/2107/7/107/7; 10/14/11; 10/20; 10/20; then `nested lexical graph clean`. Require stderr to contain exactly `wang: task panic: nested condition fault` and `wang: task panic: nested arm fault`, in order. Preserve all owner-baseline and loser assertions.

Never run the worker fixture unattended. Each path uses a fresh private directory. After `nested baseline`, create `nested-release-first`; after `outer condition committed`, release `nested-release-outer`; after `inner condition committed`, release `nested-release-inner`; after `inner arm completed`, release `nested-release-merge`. Expect one `nested converged` and empty stderr. Verify no new thread identities and one fewer PE gate thread after each observed release. Use deadlines and always wait for or reap only the owned process tree.

## Foshan Windows scoped evidence

Exact source 7863a0b100f6a7764073a72efe84c7462616106a on sealed D3; rebuilt runtime 20A9645D1F5FC6423DA1AEF6E90C0E75D012C0B452F0A3D48711695EB9E42D92; enabled CLI 32948DCD1ED148F61097FA13CF753519C1543409900A355DE89EA9B3696512FD. Five front-end tests, both old serial and new nested scheduler groups, and guarded Win64 lowering passed. The bounded private C probe checked 10 schedules and 16 rejected registrations, with the two expected fault messages. Actual nested_graph and nested_workers source VM, cold no loose source and self-linked PE agreed with exact originals. Captures/receiver checks covered 63 to 7 to 71 and 7 to 1, strictly selected arm, no late fault effects and retained outer owner; controlled actual Win64 nested gate thread counts 5,4,3,2 with no new IDs. VM/cold fixed pools were constant. Cold SHA-256 graph 4B296E8E2D1C07C6DE32D91EF48BD0F31EBED8BD49DFF24FE7A80AAD0F25E5B4, workers 78F1FFAE95D0D6113E74CD356D071DAAF84B4C4FC72051DB56CE93B39EE89A9F. Earlier enabled D3 ABI3 refused by reproof before install; public W22 disabled ABI2 refused its header. No owned process remained. No same-source D4 flag-off rebuild, production activation, other platform or broader graph coverage is claimed.
