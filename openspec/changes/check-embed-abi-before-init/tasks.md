## 1. Admission and external consumer

- [x] 1.1 Add a guarded v1 initializer, status and C/Rust declarations; document compatibility and storage.
- [x] 1.2 Supply an independent C host and a separate x64 Rust layout/status check.

## 2. Windows evidence

- [x] 2.1 Check the Rust x64 MSVC layout and status table on the exact source.
- [x] 2.2 Build the real DLL and link only its import library. Run the isolated C consumer with the matching DLL and record all hashes, statuses and Job lifetimes.
- [x] 2.3 Validate this change and the engine-runtime spec in strict mode.
