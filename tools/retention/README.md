# wang-retention

A Wang tool for reading **Cranelift** build evidence. Written, pending verification. It reads a manifest, not source files or binaries. Run from the repository root in PowerShell 7:

```powershell
wang build-bin examples/hello.wang --backend native --no-plugins -o build/hello
wang run tools/retention -- --list --imports build/hello/wang.pack.json
wang run tools/retention -- --why m0::main build/hello/wang.pack.json
```

Use a key from `--list` for the exact build. `--why` follows one path back to an entry or global initializer. A symbol that is not visible in a stripped image may still have machine code. `--imports` reports object relocations and observed library names, not a full inventory of dynamic dependencies.

For Windows x64 self-linked builds, the summary also shows retained and omitted runtime chunks and raw input bytes. These counts exclude the generated user object and do not measure final file savings. `--imports` adds retained runtime entry names; they are not DLL exports. No PE totals are inferred for other linkers.

Exit codes: 0 for help or a report, 2 for usage, 1 for application-level input and evidence errors. Malformed JSON uses the runtime's parser diagnostic. VM, C++ and older manifests without native evidence are rejected. See [the protocol](../../docs/native-retention.md).
