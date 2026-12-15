## Boundaries

The reference is `crates/wang-core/src/builtins.rs` (Sys.FsWriteTextAtomic). `crates/wang-core/stdlib/fs.wang` calls that primitive and panics on an error envelope. `examples/order_report/src/main.wang` refuses an existing output, then calls the wrapper. Keep both consumers and the VM unchanged. Only `crates/wang-aot/src/runtime_types.c` owns the Windows platform fix, after existing capability, sandbox and ancestor/leaf checks. No new user capability is granted.

## Sequence and ownership

1. Reject a truncated, non-round-trippable or over-budget destination before creating directories. Convert the resolved path for handle rename using the current ANSI/OEM file API mode, not an unrelated UTF-8 interpretation. Check byte round trip and separator identity. Keep ordinary Win32 path limits and create only missing parent components below the checked root.
2. Append `.tmp-00` through `.tmp-0f` to the full file path. Try CREATE_NEW, sharing disabled. Retry only file-exists errors, at most 16 attempts. No filename is proof of ownership. Use GENERIC_WRITE and DELETE on the newly created stage only, not a public stream slot or broad delete grant.
3. Write at most 65536 bytes per request by actual progress; refuse zero or out-of-range progress. Flush even an empty file. Use SetFileInformationByHandle(FileRenameInfo) with ReplaceIfExists and the complete destination. This is the sole commit, **before** close so the identity cannot be lost.
4. Before commit, save the first error, mark removal by FileDispositionInfo on that same handle and close once. Report possible residue if disposition or close fails. Never do a pathname-based cleanup or touch a colliding file. After commit, close once; if it fails report a committed cleanup fault, never delete or retry.

## Layout, risk and rollback

Win64 SDK 10.0.26100.0: winbase.h FILE_RENAME_INFO (DWORD union first, aligned null HANDLE, DWORD name length in bytes excluding terminator, WCHAR tail); FILE_DISPOSITION_INFO (BOOLEAN); minwinbase.h file info classes 3 and 4. These are internal platform structures, not Wang data layouts. No CRT or new runtime object. The existing COFF linker maps the new functions to kernel32.

Not a guarantee of power-loss recovery, adversarial concurrent parent replacement, locale-independent path support, successful cleanup after an OS failure, or parent-directory rollback. No change to existing file permissions, ACL policy or general resolver. See the [focused gate](validation.md). To roll back, revert this source with the matching Types object and CLI; do not mix a prior object with a new source marker.
