# wang-retention

A Wang reader for **Cranelift** build manifests. Written, pending consolidated verification. The default unit of inspection is the **module**. Run in PowerShell 7 from the repository root:

```powershell
wang build-bin examples/hello.wang --backend native --no-plugins -o build/hello
wang run tools/retention -- build/hello/wang.pack.json
wang run tools/retention -- --list --imports build/hello/wang.pack.json
wang run tools/retention -- --why m0 build/hello/wang.pack.json
```

The first line reports the target and included/checked module count. Each row has the build-local ID, file name and state, for example `m0 hello.wang included`. Use the ID, not the basename: distinct modules can have the same name. An excluded module can still appear in the checked source graph. The report does not enumerate packages the compiler never loaded.

- With no query, all modules are shown. `--why m0` selects a row and shows one source import path from the entry module, not a runtime call stack. A disconnected node is reported as unavailable. Add `--list` to keep all rows.
- `--imports` shows direct import IDs, package edges and observed image libraries. An unavailable import table is not evidence of zero dependencies. Object references and PE entry names appear only if present.
- When the Windows x64 self-linker provides them, the summary includes runtime domains and input chunk/byte counts. Omitted raw bytes do not measure final file savings.

Module inspection does **not** require a list of functions, globals, or symbols. For optional diagnostics only, rebuild with `WANG_RETENTION_DETAILS=1` and query an exact function key such as `--why m0::main`. Without those tables this query reports a diagnostic; the tool does not infer a function decision from module inclusion. Old reports without module states derive them from `excluded`; legacy function-only reports keep their existing view.

The tool reads only the manifest. Exit codes: 0 for help or a report, 2 for usage, 1 for application-level input or evidence errors. Malformed JSON uses the runtime's parser diagnostic. VM, C++ and manifests without native evidence are rejected. See [the protocol](../../docs/native-retention.md).
