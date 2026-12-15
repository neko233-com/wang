# Windows x64 checker result

On `a35189a6066183d952761c0a235ab09180b976a2`,
`async_view_carriers` passed all six tests in the
[shared core invocation](../check-immutable-interface-initializers/verification.md).
The checker verified `E_VIEW_ASYNC` and exact source slices on the rejected
inputs. No rejected program was loaded, instantiated or run.

- Fifteen structural shapes were compared with synchronous controls.
- Forward references and cycles were checked with and without a view seed.
- Qualified imports separated classes with the same short name.
- An unused implicit receiver was checked at its own signature.
- Contextual targets, producers before erasure, casts and results were checked.
- Function types and unrelated payloads remained valid controls.

The test executable SHA-256 was
`E06C3C1D3D1630C8EA64FAAB873AA66058F8740669BAAE73007A3A004B95218A`.
Core Job receipt:
`3D7E1045961DA29128E20DC18B04D46009A5754C9A5A2EBD52498F4B5DBF794B`.

`openspec validate reject-async-view-carriers --strict` had already passed
on `db921798d1506a42adb74c7b67daae87f0efbae0`. The change directory was
identical at the tested candidate; its scoped spec SHA-256 was
`7AFD10527BD0BF7AA385C7FFA1CB582AF7B342D377CA6B62F2AB26148913B56D`.
Prior receipt: `65A9C827EF48C511E2AE24BCA8F55F5FF1AD4F3FEAB054E560DFBC7B83B8C782`.
Only the common `language-core` spec and the interface change were validated
in the new run. The prior scoped Job and the shared run all returned 0
with both streams drained and no forced termination.

The six cases are not a rerun of the separate direct-view code/span suite.
Task 2.2 remains open. No carrier-specific VM or PE was run. This evidence
does not establish containment of opaque values with no visible storage
type, or general safety of asynchronous execution.
