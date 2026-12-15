## ADDED Requirements

### Requirement: R20-atomic-byte-buffer — Publish owned byte assets by replacement

`Sys.FsWriteByteBufAtomic` MUST accept only a string path and owned bytes, honor existing Sys, write, sandbox and commit fences, and report ordinary fs errors through `fs.write_byte_buf_atomic`. VM and default Win64 MUST stage and flush the exact byte extent without text conversion or NUL truncation, then atomically replace the target; denial before commit MUST leave it unchanged.

#### Scenario: Reject non-owned input

- **WHEN** a caller supplies a raw pointer or non-owning memory view instead of owned bytes
- **THEN** the operation MUST refuse it.

#### Scenario: Preserve bytes without hex conversion

- **WHEN** the ordinary VM or default Windows x64 self-link stages an owned byte buffer for publication
- **THEN** the operation MUST NOT convert the payload to hex.

#### Scenario: Preserve native staging and commit semantics

- **WHEN** the default Windows x64 self-linked runtime publishes an owned byte buffer
- **THEN** it MUST retain the existing atomic file operation's staging and commit-point semantics.

Concurrent path mutation, crash recovery, and power-loss durability are outside this requirement.

#### Scenario: Replace a previously published atlas and an empty asset

- **WHEN** a permitted local workflow publishes a bounded PNG containing both high bytes and NUL and publishes an empty byte buffer over another existing file
- **THEN** the first target contains the exact complete PNG and the second file exists at length zero, without stale suffixes or changes to another owned sibling.

#### Scenario: Denied update retains the last good asset

- **WHEN** the same isolated workflow revokes its own write grant before attempting a new publication
- **THEN** Sys.FsWriteByteBufAtomic returns PermissionDenied, the original PNG remains byte-for-byte identical and no new staging item is left in that workflow's directory.
