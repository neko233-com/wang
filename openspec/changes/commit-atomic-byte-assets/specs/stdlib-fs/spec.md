## ADDED Requirements

### Requirement: R20-atomic-byte-buffer — Publish owned byte assets by replacement

Sys.FsWriteByteBufAtomic MUST accept a string path and owned bytes, not a raw pointer or a non-owning view. The operation MUST obey the existing Sys module, write-grant, sandbox and commit fences. The Wang fs.write_byte_buf_atomic wrapper MUST surface failures using the ordinary fs error convention.

The ordinary VM and default Windows x64 self-link MUST write the explicit received byte extent without text/hex conversion or NUL truncation, then flush the complete staged file before publishing it over the target. Denial before commit MUST not truncate or replace the old target. Native self-link MUST retain the existing atomic file operation's staging and commit-point semantics; support for concurrent path mutation, crash recovery and power-loss durability is outside this requirement.

#### Scenario: Replace a previously published atlas and an empty asset

- **WHEN** a permitted local workflow publishes a bounded PNG containing both high bytes and NUL and publishes an empty byte buffer over another existing file
- **THEN** the first target contains the exact complete PNG and the second file exists at length zero, without stale suffixes or changes to another owned sibling.

#### Scenario: Denied update retains the last good asset

- **WHEN** the same isolated workflow revokes its own write grant before attempting a new publication
- **THEN** Sys.FsWriteByteBufAtomic returns PermissionDenied, the original PNG remains byte-for-byte identical and no new staging item is left in that workflow's directory.
