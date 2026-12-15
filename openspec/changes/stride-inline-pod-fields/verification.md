# F3 verification: fixed POD field stride on Windows x64

The measured source was `86db3871c6e6afad308e4b90fc2d4566f8693b58`
(tree `b620e91cad27e6e924db490bbff1d2064dc1ec5f`). It differs from
`0fd85df448665d0e9941b3e3b45936e7c7c83e46` only in a test locator. The
compiler and runner were unchanged between the two. No C source was changed
or runtime object regenerated. SHA-256 values below identify measured bytes.

## Core: 18 layout checks plus 6 shared view checks

The combined run used locked, offline Cargo with two build jobs, one test
thread, debug info disabled and the default feature selection. It was **not**
one uninterrupted green run:

1. The original `fixed_array_fields` passed 2/2 and `fixed_pod_stride`
   passed 5/6. Cargo stopped with exit 101. The diagnostic was correctly
   `E_FIXED_ARRAY_INDEX` on the index at bytes 115..116. The test's
   `rfind("i")` selected the later character in `main` (126..127).
2. The test-only correction names the formal and its use `lane`. The
   diagnostic and exact span assertions remain. Only
   `only_exact_literals_and_in_range_immediate_indices_are_supported`
   was retried with `--exact`: 1 passed, 5 filtered.
3. The three not-yet-executed targets then ran once: `unsigned_value_layout`
   7/7, `nested_value_layout` 3/3, `scoped_write_window` 6/6. These three
   executables matched those built in the first group. Total: **24/24
   distinct cases** (7 + 1 + 16). The six view cases are not additional
   layout tests. Only then was the default `wang-cli` binary built once.

| Evidence | SHA-256 |
| --- | --- |
| Original stdout, exit 101 | `93F5DAE3E059317C4BA110A160F085C4865FE2202523D8B212163FE40AC17B8E` |
| Original stderr | `F9F978DE976B813D37AC35F1A872D5C3880863D1AE49BA3059DFB2623485B377` |
| Corrected case stdout | `9700E28A9CF3E78BC8F52FCDE771B0056BEF5E1467404EDA3349CE4F73477596` |
| Remaining 16 stdout | `BB0E5CB2A297F7E4CA4B77E82E376C2A41AF7AEA9C46A58F04FF044A15E351B2` |
| Original / corrected stride test executable | `2968C032443B840D0B59E23CCDF71E25EA8B7B47F715FCF769B81DAA5B63FB94` / `7691BB29B8A92414D24897C6BE574BCA7B49CB51ED41D610BF2FD82B293CEEA3` |
| Default CLI / dependency file | `FFE7B3AE835135F95614E88911087B3A546EB31D1AAB6F018F4101654E8EACC4` / `15FD43DABC6D302267FF6A4E63888D14C38BE2DB069E9178369542CE61FF7F03` |
| Existing Types object | `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56` |
| Six ordered Types input digest (also matched the CLI and object marker) | `98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98` |

## Focused CLI, PE and spec checks: 13/13

One frozen CLI, private working directories, homes and caches. Each launched
process, including the Cargo groups above, was placed in a Windows Job before
execution, with a deadline and both output streams drained to EOF. Every Job
reached zero active members naturally; none required termination.

- **1 negative check only.** The LF copy of
  `tests/fixtures/fixed-pod/wrong-name.wang.txt` produced exactly one
  `E_FIXED_ARRAY_INIT` on `other`, bytes 256..261, line 18, columns 37..42.
  `check main.wang --json` returned 1 as expected. The rejected program
  was never executed.
- **1 strict VM test and 1 format check.** The single test in
  `tests/fixed-pod-stride.test.wang` passed with zero skips. Format checked
  one file and changed none.
- **1 logical layout query.** `layout main.wang --json` reported the
  following size/alignment in bytes: Pair 8/4, Edge 16/4, Tagged 16/4,
  Wide 16/8, Aligned 16/8, Cell 8/8 and Grid 16/8. Tagged.point starts
  at byte 4; Aligned.word at byte 8. The Edge and Tagged child hashes
  equal Pair's; Grid's equals Cell's. The 8-byte elements use disjoint
  2-word intervals. A shape fingerprint does not grant nominal identity.
- **5 commands** on matching input: source VM, `build-lib`, default
  `build main.wang --no-plugins`, cold VM from a directory containing only
  the one-module ABI2 archive after moving the loose input away, and a
  standalone x64 PE from a directory containing only `main.exe`.
  The manifest reported `bin-aot`, COFF, PE and no plugins. Each execution
  produced exactly these 82 bytes including the final LF. Only cold stderr
  contained the normal one-module install notice.

```text
123456
-6
4294967295
9223372039021348199
18446744073709551615
9223372039021348199
```

- **4 offline strict validations** of the measured change
  `stride-inline-pod-fields` and the `foundation`, `language-core` and
  `type-system-generics` specs, before this receipt was added.

| Artifact | SHA-256 |
| --- | --- |
| Positive fixture | `62805DED924402708860BA6E82B46829034EE10534B52A94AE77CFE742BF6F2F` |
| Refusal input (LF) | `7BEF4FC89D9587A88A9317305C1140C3448D3B83204FCD5D16F99208F3B228D8` |
| Layout stdout | `FAF4712E8511285614A48323FCBC6D411A60D98C6BBF3F0434C232A6188C9B51` |
| ABI2 archive | `D6E3394E4AA7AADB3E3B9BB819905EE178472A4CD4A41C2E729AD1C320D21FC7` |
| Standalone PE | `D3923E874D51A8166B166557161D4B5EEBD2BBE0C5741D2806FE252F548446EC` |
| Pack manifest | `5B961563D710CA0CF74F69889B525212D1754A07CD4EEEABE9ECA0782E0FC26E` |
| Each of the three stdout streams | `B1E98A0B2C2625896BCC99569ABBA33E910C8200FC216C47D0FDEA46363B8B89` |

This verifies literal construction and in-bounds literal projection of
immutable fixed fields (1..4 elements) within a **16-byte padded value**.
Elements are int32, uint32, float32, uint64 or checked nominal POD records.
It does not authorize non-POD or owning members, dynamic indexing, escaping
array values, arbitrary external ABI storage or larger carriers. General
reference-member destruction, cross-platform validation and the full P0
layout contract are not established by these checks.
