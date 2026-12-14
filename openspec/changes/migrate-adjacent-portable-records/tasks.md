## 1. Implementation

- [x] 1.1 Share exact field checks and canonical encoding for one adjacent migration with new required IDs.
- [x] 1.2 Add a caller-owned C entry point and document its strict input, ownership and version limits.
- [x] 1.3 Add a bounded in-memory C consumer with independent golden records and honest refusal controls.

## 2. Evidence

- [ ] 2.1 Check the current Windows x64 DLL and independent C consumer, including both explicit adjacent calls, strict read controls, live handles and merged size limit.
- [ ] 2.2 Validate the change and portable-records specification strictly.
