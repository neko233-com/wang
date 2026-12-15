# Windows x64 checked embedding admission

Measured source `1460221c7a332952d4a9e31b2fa738bb795e76a3`, tree
`c9e38ffd3488263d6cd57cd1ea3eeffb333f415e`, parent
`c02866e3e212da87f5dc393d9587928547c6fdc2`. All eleven change blobs match
`0c6e0de786d028b64c7c9cae642819b55affe53f`. Clean before and after. No tracked
source was changed during the gate.

## Independent consumer

An empty private target, debug info off for dev/test, no WANG overrides.
From the repository root, the two Cargo actions, **each once**:

```text
cargo build --locked --offline -j 2 -p wang-embed --message-format=json-render-diagnostics
cargo test --locked --offline -j 2 -p wang-embed --message-format=json-render-diagnostics --test checked_abi_layout -- --exact checked_v1_host_layout_and_statuses --test-threads=1
```

The single Rust test passed (1 passed, 0 filtered). Build outputs were
copied into an otherwise new consumer directory **before** the test build.
Using an MSVC x64 developer environment in that directory, with ROOT set
to the measured repository root, the equivalent cmd commands are:

```bat
cl /nologo /W4 /WX /O2 /utf-8 /TC /std:c11 /I"%ROOT%\examples\embed" "%ROOT%\tests\embed-checked-abi.c" /Foconsumer.obj /Feconsumer.exe /link /MACHINE:X64 wang_embed.dll.lib
dumpbin /nologo /imports consumer.exe
consumer.exe
```

C and Rust checked sizes 56/48/56, alignment 8 and every field offset for
WangConfig/WangValue/WangError on this host; the Rust test also checked
all status numbers 0 through 10. The PE imports 19 entries from
`wang_embed.dll`, including `wang_embed_init_checked` and **not** the old
initializer. No static Wang library on the link line. Same-directory DLL
and import library verified unchanged. These are host layouts, not wire
bytes or guarantees about every target.

The external C process ran once, exit 0 with empty stderr and one line:

```text
embed-v1: 5 mismatches refused; callbacks, opaque children and WNGR1 passed
```

- ABI 0, ABI 2, and one disagreement per size (55/49/55 respectively)
  each returned 10 with valid storage. Each left the prior pointer unchanged,
  the error callback untouched and a live count getter returning zero.
  Two matching initializations succeeded. Source order puts the comparison
  ahead of config access and construction; no allocation counter was used.
  Null config/output on agreement is a source guard, not a dynamic case here.
- A top-level JSON result was opaque OBJ. A nested JSON or integer retain
  returned 6. Supplying 128 to int8 returned 2 and an Option return was
  refused with 6 before either body changed its counter. A callback returning
  the wrong scalar produced runtime status 4 **after** entry. The three
  call errors delivered diagnostics without replacing result or caller slot.
- The second callback echoed five sized bytes (x, NUL, UTF-8 cat). The host
  changed the input and called the other engine before reading the complete
  result. Zero length on a string value gave the empty string. Borrowed
  container getters carried no payload pointer or token. Replacing a list
  changed the hero's reading to 99 while a separately retained old alias
  still read 37. Foreign and duplicate releases returned 9.
- The short record buffer was untouched (2); exactly 27 golden WNGR1 bytes
  survived writer shutdown. The reader's imported field survived clearing the
  caller's buffer. WNGR1 is a record format, not a version of the DLL or
  package format. No claim about managed hosts, older DLLs or other targets.
- Both `openspec validate check-embed-abi-before-init --strict` and
  `openspec validate engine-runtime --type spec --strict` returned valid.

## Scope and supervision

The seven jobs below were started suspended and enrolled in separate private
Windows Jobs before execution. All roots exited 0 and were waited; every
stdout/stderr pair reached EOF. Active counts are at root exit / after the
drain grace / final. Only the link job needed cleanup: after 3 seconds one
unidentified member remained in that Job and only that Job was stopped.
The C process itself returned after 91 ms without forced cleanup.

| Operation | PID | Limit (s) | Active |
|---|---:|---:|---|
| DLL build | 123132 | 300 | 0/0/0 |
| Rust layout test | 66844 | 180 | 0/0/0 |
| C compile and link | 37648 | 60 | 1/1/0 |
| Imports | 51472 | 15 | 1/0/0 |
| External C | 48152 | 15 | 1/0/0 |
| Change validation | 107392 | 20 | 1/0/0 |
| Specification validation | 85528 | 20 | 0/0/0 |

The first recorder stopped with `wrong test path` **after** both successful
Cargo processes. It expected `debug/deps`. The continuation pinned the
compiler-artifact JSON, source and actual image plus depfile under
`debug/build/wang-embed/6fce04720a20cc92/out`, checked the copied DLL and
import library, then ran only the remaining five operations. The two
recorders and original streams were retained separately. No retries of any
test, build or application. MSVC 14.44.35207, Windows SDK 10.0.26100.0,
stable x86_64-pc-windows-msvc.

Local receipt `abi-checked-1460221c7a/receipt.json` covers job details and the gate's
pinned input/log/artifact hashes via the manifest and its bound `inputs.json`.
The C translation unit in this checkout used CRLF; the normalized LF digest
is CC7CAF0146356F2EB2DEE1BACA7ABF27EF236E57CED367E0E9130E30AC6E026C.

| Artifact | SHA-256 |
|---|---|
| receipt.json | E8369D3CB79FDA97515BE50612239095CA600FF25BE145B7383027F8AAF390AE |
| inputs.json | 048EDD0F9F631ED87500FDFAF03051C7D9169CF0B4AC9B808A171DB08A5B515D |
| header | D1DA0D093C7ADC38AF4B18F4AE7AA619F5C272237E73BB75812E5D71C6E4FC92 |
| C source | C61830B3D5E418BB787DC631748AEDCF9502E2B69EE32CAE00B7C442794D194B |
| Rust layout test source | 6B17B3B436275C132414C430EFD741D5C6D0792320DE6C03369DC37C20F30F4E |
| Rust test EXE | 9B0807B4EEF098F0FBAB51B3EC88B5EE6D61907B07AEC046E188A75BF1E75722 |
| Rust test .d | B8767B3089711EA85DE08760BE9D563C1DF1D2BD9D5361E71FDA4235EF2A45EE |
| wang_embed.dll | 215DEC4EF4429E27448134C3C6176BD726B42E079B10A63B1B3FCEDF8EE52CDC |
| wang_embed.dll.lib | 136B8F2C5A667BA5A49CEBEE586BFF891CC8BD404EBF196A5E01E99BB9774CBD |
| wang_embed.d | E6135F0119EB73F6F560320C86E38DFA6D83596B911BE1909436663DA8426474 |
| consumer.obj | 5E0E3102A0DDD9FC22500526DB07DB43F297C69E658AA818F85BBF2F7A95549E |
| consumer.exe | 35E50FC8A1453AF095386EF5730881478697FC0FE5665FB7CB37B436877CEC41 |
| Import table dump | AD352F01DFB14DAF2E25B22F90D2179B38495F98ACE45E8C0FE6175EEF168E17 |
| C stdout | 1B2B120B8339E6326A7CC6538AE637AB121CD1784BA1F82AFE25C7CFD8EC73FE |

This verifies a concrete Windows embedding boundary, not all raw DLL signatures,
general callback declaration checking, retained-token migration after reload,
library unload, process isolation, or the entire FFI/platform matrix.
