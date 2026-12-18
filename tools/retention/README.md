# wang-retention

A Wang reader for **Cranelift** build manifests. Written, pending consolidated verification. The default unit of inspection is the **module**. Run in PowerShell 7 from the repository root:

```powershell
wang build-bin examples/Hello.wang --backend native --no-plugins -o build/hello
wang run tools/retention -- build/hello/wang.pack.json
wang run tools/retention -- --list --imports build/hello/wang.pack.json
wang run tools/retention -- --why m0 build/hello/wang.pack.json
```

The first line reports the target and included/checked module count. Each row has the build-local ID, file name and state, for example `m0 Hello.wang included`. Use the ID, not the basename: distinct modules can have the same name. An excluded module can still appear in the checked source graph. The report does not enumerate packages the compiler never loaded.

- With no query, all modules are shown. `--why m0` selects a row and shows one source import path from the entry module, not a runtime call stack. A disconnected node is reported as unavailable. Add `--list` to keep all rows.
- `--imports` shows direct import IDs, package edges and observed image libraries. An unavailable import table is not evidence of zero dependencies. Object references and PE entry names appear only if present.
- When the Windows x64 self-linker provides them, the summary includes runtime domains and input chunk/byte counts. Omitted raw bytes do not measure final file savings.

Module inspection does **not** require a list of functions, globals, or symbols. For optional diagnostics only, rebuild with `WANG_RETENTION_DETAILS=1` and query an exact function key such as `--why m0::main`. Without those tables this query reports a diagnostic; the tool does not infer a function decision from module inclusion. Old reports without module states derive them from `excluded`; legacy function-only reports keep their existing view.

## Checked-source impact query

`--affected mN` answers which checked modules import a given changed module,
directly or transitively. It is exclusive with `--why`, `--list`, and `--imports`.
It works with the normal and bounded Windows entries and does not require
`WANG_RETENTION_DETAILS`.

```powershell
wang run tools/retention -- --affected m4 tools/retention/examples/impact.pack.json
wang run tools/retention/src/Windows.wang -- --affected m4 tools/retention/examples/impact.pack.json
wang test tools/retention/tests/Impact.test.wang
```

The source-only example is a synthetic manifest, not a build receipt. Its
expected order is `m4` (0), `m2` and `m10` (1), `m0` (2), and `m12` (3);
`m90` is disconnected. Both commands are intended to emit a single
`wang-retention-impact/1` JSON object with `changed` and `affected` fields.
Each impacted row carries the build-local `module`, display-only `file`,
`excluded` flag and minimum `hops`. Included and excluded modules both
participate, cycles terminate, and equal-hop rows are sorted by numeric ID.

The graph budget is 4,096 modules and 65,536 direct import edges. Duplicate
IDs and edges, dangling imports, invalid used graph fields, and unknown module
keys fail without a partial report. The mode describes only the checked
**source graph**; it is not actual cache invalidation, runtime reachability,
file authentication or permission evidence. It opens no files named in the
manifest. Source fixtures are pending the consolidated Windows campaign.

## Bounded Windows input

For an explicit Win64 source-VM read, use:

```powershell
wang run tools/retention/src/Windows.wang -- --list --imports build/hello/wang.pack.json
```

This entry shares the normal options, JSON parser, and report renderer. It uses the Windows held-file reader, accepts up to 1 MiB (1,048,576 bytes) with one extra byte only to check EOF, and validates UTF-8 before JSON parsing. An over-limit or invalid UTF-8 file returns exit 1 with `LimitExceeded` or `InvalidUtf8` on stderr and no report on stdout. The default package entry above and its other-platform behavior are unchanged. The bounded entry is not an AOT qualification.

For a focused local check, use a genuine successful native build's `wang.pack.json`. The normal and bounded entries should emit identical reports for it. Add only ASCII spaces up to 1,048,576 bytes and verify the bounded report is unchanged. One further space must instead be rejected; a malformed UTF-8 byte in a quoted module label must never become a different label. The tool opens only the explicit input manifest, not the image or any paths named inside it. A report describes retention and observed imports, not package grants, runtime authority, or artifact authentication.

The tool reads only the manifest. Exit codes: 0 for help or a report, 2 for usage, 1 for application-level input or evidence errors. Malformed JSON uses the runtime's parser diagnostic. VM, C++ and manifests without native evidence are rejected. See [the protocol](../../docs/native-retention.md).
