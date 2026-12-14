## Design

Share archive buffer marshalling. Choose the existing hot/cold P/Invoke entry point explicitly inside the wrapper, leaving the native runtime and ABI untouched. Invoke the checked-in wrapper from a real .NET process loading the DLL by absolute path. Build all three test archives with the actual Wang CLI.

Owned files: `examples/embed/WangEmbed.cs`, its README, the independent Windows smoke and the engine-runtime requirement. No core VM, linker or device bridge changes.
