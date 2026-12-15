## ADDED Requirements

### Requirement: Pinned Rust request generations

An opt-in Rust service MUST pin each admitted stable-symbol request to one checked generation until the request is consumed or dropped.

#### Scenario: Publish while a checked call is in flight

- **WHEN** a valid replacement is committed while an old owned request is executing
- **THEN** future requests resolve the same stable symbol in the newly published checked graph, without replacing the old request's executing VM
- **AND** each request uses its own caller-thread VM and returns a copied scalar result with the generation that produced it
- **AND** a weak retirement receipt can observe release of the old checked graph without prolonging it

#### Scenario: Reject an incompatible or uncertified offer

- **WHEN** checked source changes a prior service signature or package identity, widens capabilities, or an offer belongs to another publisher or older generation
- **THEN** the attempted operation does not publish or revoke existing requests

#### Scenario: Restrict the stateless request role

- **WHEN** the host opts into the in-memory stateless request service
- **THEN** checked input cannot declare globals, launch Wang workers, call externs, or reach any builtin other than the exact zero-argument int64 Time.NowMs
- **AND** that operation uses only the request's explicit virtual clock when allowed by both the manifest and the checked role
- **AND** the serial session, trusted stdio and native archive/C ABI behavior are unchanged

This receipt concerns the checked graph only. It does not authorize DLL
unload or imply cross-request writable state, native execution,
arbitrary caller quiescence or preemption.
