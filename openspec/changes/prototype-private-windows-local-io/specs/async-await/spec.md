## ADDED Requirements

### Requirement: Private owned local I/O completion prototype

The Windows x86-64 MSVC test runtimes MUST verify that bounded internally owned byte reads can complete existing Task tickets without occupying a Wang worker while the operating system is pending. This requirement is for the isolated probe only; checked Wang programs MUST NOT gain a new API or a different console I/O contract.


#### Scenario: Waiter observes a real byte while siblings park

- **GIVEN** 31 inherited reads, one independent read, and checked Task continuations awaiting the two outcomes
- **AND** the endpoints are internally created, non-inherited, local-only and peer-authenticated without exposing names or handles
- **WHEN** the isolated controller writes to the independent authenticated endpoint
- **THEN** the kernel-acknowledged byte `73` succeeds, its continuation resumes, and the VM still has an ordinary worker available while all reads are pending
- **AND** the freestanding probe measures one extra physical reactor for 32 pending reads, not 32 workers, and refusal at the cap adds no child

#### Scenario: Parent cancellation and a late kernel success

- **GIVEN** the inherited reads have genuinely pended in the kernel
- **WHEN** the parent cancels
- **THEN** every inherited operation completes once after the pinned descriptor and byte are released on actual `ERROR_OPERATION_ABORTED` and no result, the cancelled branch is observable to the existing Task waiter, and the parent drains
- **AND GIVEN** an independent successful kernel packet held before Task publication, **WHEN** cancellation wins, **THEN** no byte becomes visible and the next idle reactor can independently read byte `0`

#### Scenario: Private fixture leaves production untouched

- **GIVEN** `scripts/verify-windows-private-local-io.ps1` runs on Windows x64
- **WHEN** it executes the targeted VM unit, self-links the diagnostic PE and gates 32 simultaneously pending reads
- **THEN** both runtimes drain their operation/Task ownership, the PE restores its warmed OS thread identities and process handle total, and the ordinary runtime COFF matches exactly
- **AND** these tests MUST NOT claim general nonblocking console, file, network, hosted or cross-platform I/O.