## Context

R3 already uses a unique, same-directory staging file and a single replacement. R4 metadata is a separate build receipt, never an authorization input. The ordinary CLI used to make the report a second fallible operation after archive publication.

## Decisions

1. Serialize the existing JSON before publication. Use the same checked encoder and archive path resolution. The archive remains in staging while the report is prepared.
2. Never truncate on open. Distinguish an existing destination from an exclusively created one. On Windows, use a non-shared handle, do not follow a final reparse point, and refuse multiple links before modifying an existing report. Keep the original bytes for rollback, including the distinction between empty and absent.
3. Sync changed bytes before replacing the archive. If writing or replacing fails, restore bytes through the retained handle, or mark only the freshly created Windows handle for deletion. Do not follow the path again to delete a possible successor. Append a separate restoration error without dropping the first error.
4. The Windows dependency is the existing locked windows-sys 0.101.0 with Foundation and Storage/FileSystem bindings. No registry package upgrade is required. Unix uses advisory locking and checks device/inode on removal, not a guarantee against nonparticipating writers.

## Trade-offs

The old report is buffered while the archive is staged. Reject an incoming report over 16 MiB before reserving its path; reject an existing report over that same limit using the reserved handle before allocating or reading a backup. Both are pre-commit failures and require no report rollback. Existing reports must be readable and writable. Readers can observe a sharing error during the reservation. This is not a crash-consistent two-file transaction, a cross-process snapshot, an all-workspace rollback, or rollback of lifecycle hooks. A failure after a successful publish in a separate hook is outside this boundary.
