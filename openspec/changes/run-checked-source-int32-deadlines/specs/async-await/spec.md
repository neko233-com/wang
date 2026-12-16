## ADDED Requirements

### Requirement: Stock Windows source can run one checked Int32 deadline

For source files, only the fresh one-shot Windows x64 MSVC source route with no selected named profile MAY use this checked deadline proof. The driver SHALL check the exact global-free import-free entry and the original immutable worker/capture/await identities. Only the exact bound finite worker and print/return suffix are admitted. Other executors MUST NOT interpret the program through a legacy status, archive, hosted, watch, or native fallback.

#### Scenario: A successful deadline binds only after retiring physical owners
- **WHEN** the exact typed worker delivers a successful Int32 candidate before the monotonic observation budget expires
- **THEN** the root MUST confirm retirement of its original timer, ledger and worker before exposing the result or executing printing

#### Scenario: Timeout cannot publish a result or reuse a timed-out owner
- **WHEN** the checked worker fails or the result observation budget expires
- **THEN** the root SHALL report the checked failure, prevent result binding and attempt bounded cleanup of the same owner
- **AND** the initial stock profile SHALL use an independent two-second monotonic await budget and a separate bounded two-second cleanup wait, regardless of the valid Task.AfterMs timer duration
- **AND** a valid 60,000 ms delay MAY therefore cancel and retire before natural timer completion; this MUST NOT redefine general AfterMs, SleepMs, or synchronous Join
- **AND** if physical cleanup cannot be proved, the stock executable SHALL fail without exposing a reusable execution or discarding custody before termination

#### Scenario: No one can reuse the source executor's authority
- **WHEN** another executor, archive opener, or root shape attempts to reuse the source execution route
- **THEN** it SHALL be refused before entering the worker or continuing after an unchecked await
