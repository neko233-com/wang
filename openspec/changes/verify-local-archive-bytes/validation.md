# Local archive verification · Windows x64 MSVC

Measured source `de061b41e52801ac9d0454439f8099017301470a`, tree
`c6f329cb25be4ec1eb846c336aa2b7df4593e5c6`. The [paired native gate](../prune-by-checked-package/validation.md)
records the first compile failure, the correction, and the shared Job accounting.
This was one local, default-mode run, not a complete package or platform sign-off.

## Commands and results

```powershell
cargo test --locked --offline -j 2 -p wang-cli --bin wang --message-format=json-render-diagnostics -- verify_lib::tests:: --nocapture --test-threads=1
openspec validate verify-local-archive-bytes --strict
openspec validate wanglib-packaging --type spec --strict
```

4/4 in-process tests passed; both strict checks passed. These tests compared
ordinary encoder bytes for relocated local sources (including an embedded
library and a relative import), changed effective profile, and strict EOF
differences. Missing candidate, unsupported lock, unknown profile and nonlocal
dependency all returned **unverified**, not a byte mismatch. No untrusted candidate
was decoded or run. Test executable SHA-256:
`397E68B9DEDFF72F6B60043CDA9143F116003F437ACDCD1A2F1CE9C412A99AE1`.

## Five separate, bounded CLI calls

The paired integration target supplied the only non-test CLI (SHA-256
`DD17F8D7A2D7B36961C3A705F3549FF27CAEE01B3619AFE48FAC6E124E9CFD0A`).
In a private directory, the local app imported `Tone` and `tone` from two
distinct path packages, both `palette` 2.0.0. The relocated copy added
nonexistent before, after and failure hooks. The root and one dependency had
version-1 locks. No real remote was supplied.

1. `wang build-lib original/app -o scene.wanglib` exited 0. Ordinary server ABI 2,
   658 bytes, SHA-256 `47E1BC3D6EDD2E8F77D90247719DF4BA82EACBC979583EA141927C349367D5BA`;
   report `7F9499065175FE6253985F81AA511D0029FA6C69370ECD8214FD05239FE66CB5`.
2. Each remaining row ran
   `wang verify-lib scene.wanglib --source relocated/app --json` on the same candidate.
   All four returned the `wang-verify-lib/1` document with empty stderr.

| Trusted reference before invocation | Exit / status | Measured evidence |
| --- | --- | --- |
| Relocated equivalent input | 0 / match | Both hashes and lengths equal; three source digests |
| Only second path package return literal changed from 8 to 9 | 1 / different | Only one input digest changed. First difference at byte 437 (zero-based). Expected 658 bytes, SHA-256 `FB1807A6CB1DC4490F93E62DF5FFD07C845BE0C7EF99B8C384E77B1B49ADA56E` |
| Restore 8 | 0 / match | Entire response identical to first match |
| Replace second path edge with a nonlocal declaration | 2 / unverified | `E_VERIFY_NONLOCAL` on the import; null evidence; no remote location in diagnostic |

The harness compared file hashes, directory entries and modification times
immediately before and after **each** query, independently of deliberate edits.
No change to either project's sources, manifests, locks, candidate or report,
and no hook product, new private Wang home or Git trace. The subprocess search
path contained only an empty directory, and `GIT_ALLOW_PROTOCOL=none`.
The local-only loader rejects the nonlocal edge before resolution; absent trace
alone is not proof of process identity. The five 15-second Jobs finished
naturally with both streams closed and zero members remaining. Each reported
two members in total; the additional member was not identified.

Scope: local ordinary bytes for explicit reference inputs. No Git-backed
reproduction, signature, provenance guarantee, concurrent snapshot isolation,
package installation or non-Windows claim.
