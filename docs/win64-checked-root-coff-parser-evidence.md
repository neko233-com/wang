# Checked-root COFF parser V1: synthetic evidence only

Tested source `65314b3c46cf2aa20e6a23ac8f72ee65c728195f`, tree
`b97db9fbdb924f847d16dd2fee451592361f9b71`. The only execution was the ten
pinned in-memory synthetic format tests under isolated CPython 3.14.7 on
Win64. No producer mode, real COFF, assembler/compiler, native link, packaged
binary or Windows application was invoked or read by this test job.

| Frozen input or result | SHA-256 |
|---|---|
| Source/test input inventory | `B16EB17D6C40D2E7BD0A186DCF1A3BCFADD863DB3C372642A5DB88A1116D9E11` |
| Verified synthetic bootstrap | `CBD10557F5722A1DD97C2C6BC84D5D8AC8DC65738166B35692870D933D7F4603` |
| Original pre-start guard | `B81DAB0F3F4881237AF3D5A580C1E4A7E4E21B9CCBB4BF6FC01FF4B79FD38206` |
| Original pre-start failure observation | `B8F838226EDEBECBBDF456F6440E031CD8EB0F2FF62984564D21EBA19B132053` |
| Actual wrapper guard | `7F0E2BB061B3262F98B8C66AE1D0834CA5BBDF0525A8D2AEBBDF74573C34078D` |
| Pinned CPython executable | `4942B86A6597E5AEE0128DAA00050ED79BC21F6E709A78EB19CBFEB0C2F39AC9` |
| Admission receipt | `0AA3244AF557DE598743320344AAC6A000C183992FB0F5A3CED21C59399A8E73` |
| Actual final receipt | `B9C49BE94271AD369D573497246D7AEEE330A4330207F7B0108CCC560BE34AFE` |
| Raw stdout (8,428 bytes) | `D0DBA2E2CB94978CE23A4F02FFA012052A4E6F7ECF144E353AE498ADD54133C5` |
| Raw stderr (1,662 bytes; verbose unittest report) | `38B5F7190CE242A46866B7C9487E73F80CFFAF077D9A5931A97DC25B8C188099` |

The first guard stopped before admitting Python when its scratch variable
collided with PowerShell's case-insensitive read-only HOME variable. The
original directory and input bytes were preserved. The reviewed replacement
only renamed that local and selected a fresh, equivalent isolated scratch
root. No Python process was started by the first guard.

The lone actual Job admitted PID 103968 as its sole member **before**
execution. Python returned 0 at 1,104 ms, both redirected streams reached
EOF, and the Job reached zero active processes naturally at 1,466 ms within
the 15-second budget, without a forced cleanup. The test runner reported
10 pass, 0 fail, 0 error and 0 skip (14 ms inside unittest). Its 81 observed
standard-library module path/digest reports were independently read back from
the pinned installation. That is a Python test environment observation,
not proof of a native toolchain's runtime DLL or header-read closure.

The synthetic checks covered retained directive, unwind, relocation, BSS,
symbol and association identity; deterministic stack projection over two fake
paths and timestamps; the raw byte-sensitive ENTRY marker; privacy
rejection in retained data at both UTF-16 alignments; and strict rejection of
unknown or referenced metadata, bad section ranges and unsupported
relocation kinds. No fixture represented a production compiler binary or a
vulnerability reproduction.

This is not validation of canonicalizing a real MSVC object, compiler output
determinism, absence of private bytes from an actual package, authoritative
compiler read closure, optional pack release provenance or fresh selected
PE behavior. Keep the optional producer unmerged/unpublished. The next
possible gate requires independently approved exact tool, source, headers
and read provenance, two fresh neutral-path build sets, validated canonical
bytes and a separate real selected CLI/PE proof. No asset or release
receipt accompanies this docs-only record.
