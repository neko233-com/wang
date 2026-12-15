# Byte-slice owner verification (Windows x64)

The resolved two-bound `byte[].Slice` copies data; it does not publish the original
owner. The positive case starts with a private `Bytes.New`, not an alias. A
view of its snapshot survives a write to, and two grows of, the original. The
owner contributes 41, the independently written snapshot 88, and the two
side-effecting bounds contribute 12 (lower then upper, once each). The fixture
also checks an embedded zero, 255, newly zeroed storage and an empty end slice.

## Focused core run

- Revision `585bb2f3d16f4066949a9c059a5ca0864996f9c2`, tree
  `846593a53dfa53407fe13d692e81688b48a5193d`. One locked, offline
  `-j2` run of the four targets in [tasks](tasks.md), single test thread per
  binary, with `--message-format=json-render-diagnostics` to identify the actual
  test images and dependency files. **19 passed**, none ignored or filtered.
- The three new refusal tests check 13 sources without executing them: both
  bounds still visit escapes, prior exposure is not reversed (including joins
  and a loop backedge), a user function named Slice has no special privilege,
  and the copy gains no grow/read-window/write-window authority. The new
  positive test also checks that copying an expression ID alone does not confer
  the checked grow right.

| Target | Passed | Test executable SHA-256 | Dependency file SHA-256 |
|---|---:|---|---|
| `byte_slice_owner` | 4 | `0F3CBCD1777A7E15E8D71314F713A9ECE04131BAC9B45A65FDF4E9F4D78CCF78` | `DA18C9E3B4ADF825CA3607D4B7348539DCCFB5ED9D57D7F8D4513BD129E33E39` |
| `byte_growth` | 5 | `51FD81F773E1B0B6A816B6125336189D9F087220F6019A802A6E3C64CE8B6662` | `89093DB5F4B93D3CB620084715ED90F63BD93F210D3C886502FA4FF751FAFB0A` |
| `f2_scoped_window` | 4 | `03E9FDA0473D55E6567739341C734F857DB97C86812637B134F11DC2382609FC` | `80CBF47CB1928DFE098FD130410EAF83455A85BCA5E39386776A04A5BDA60C27` |
| `scoped_write_window` | 6 | `A2B7E006F53CAEA3B4043D72377FBA3D54A83E3875751410F72EE4666EAFC418` | `3B49AEB32E9A470304CC0965C66A024C5D83CA0AB744D5510C9B84F0158062F6` |

## Eight consumer jobs

Combined revision `a4d9715a9382a9b9bf67ae76e751d25740a2fec8`, tree
`b9e95a710d0aa4a60774e72d9bd6996ed2044133`. All nine change paths
matched the core revision, including the healthy input
`tests/byte-slice-owner.test.wang` (SHA-256
`81F8DAD595085A9F6F46DB50D90431D2C6DAE9143AB511872DAD31F966F049EA`).
The frozen default CLI, its dependencies and the complete four embedded
runtime objects were verified before execution. No rebuild or replay of the
19 core tests was part of this step.

1. `test --strict -j 1`: 1 passed, none skipped or failed.
2. `format --check`: 1 checked, 0 formatted.
3. A byte-identical copy as `main.wang` ran in the source VM.
4. `build-lib` produced a `wanglib/1` ABI 2 archive with just `main.wang`,
   the exact source, required module `Bytes` and zero links.
5. `build main.wang --no-plugins -o native` produced the default self-linked
   `bin-aot` COFF/PE for `x86_64-pc-windows-msvc`.
6. With the external source retired, only the archive was supplied in a new
   working directory and fresh home. Stderr was just
   `[wanglib] installed main v0.1.0 (1 module(s), entry main.wang)`.
7. Only the PE was copied to a separate empty directory and executed.
8. `openspec validate preserve-byte-owner-across-slice --strict`: valid.

Steps 3, 6 and 7 each emitted exactly `4188\n12\n` (8 bytes, LF); source
and PE stderr were empty. No native test rerun or denied program execution.

| Evidence | SHA-256 |
|---|---|
| Shared CLI | `62F8434E2AEE22B619DD2418757DA08B3E5F15750E6D946E11685465D191E69C` |
| Aggregate dependency file | `84F3104FD173F4E06ADDF78DBF79701A7D96AD5B6F577AEE44975F50387FB111` |
| Shared build artifact map | `01A7DC64B0E8BB88E1157273570CC62FFD00A4411A9540771B85E31DD0BE7602` |
| Archive | `8C7CD3119DA80C73EA27D466AA61F7D84DFF58A68772BABEE1AE394A80A360BC` |
| Pack manifest | `9E53E2C11B05BE8C55D427C171ECF3C1054970DC3F4FC48188D36C89DFB80286` |
| Standalone PE | `65691A81AC94F75287741368C0F1091D7EA3A1C76B3727D3A7000CCAF3E2EC40` |
| Each program stdout | `0FDB803D9D77540D557CEB923D4146D0B34F354048E1D4F8D425CB374C754EAB` |
| Core record index (29 files) | `55BC08BCB95E0198F0F7EB92701FD638106474E29C12C58F20D1E109CC411BD7` |
| Consumer record index (55 files) | `042061A6969A8F7DDF116EA1815C6AE4B55C26DB17422EA4437B3F435B68D8CF` |

The core invocation and all eight consumer jobs were bounded and enrolled
before execution. Each returned 0, both streams reached EOF and every Job
drained without intervention. For the standalone PE the first post-exit
sample was 1 active process; it reached 0 naturally before cleanup.
These checks do not establish broader view lifetimes, thread safety or a
general ownership grant to copied buffers.
