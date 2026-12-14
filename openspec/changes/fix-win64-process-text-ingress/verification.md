## Focused Windows gate

Do not launch older products with malformed text. Use a fresh isolated Windows x64 MSVC checkout containing the selected source and one newly rebuilt `crates/wang-aot/assets/runtime-types-x64-windows.obj`. Use the repository's freestanding reproducible flags; leave the other three objects unchanged. Rebuild the CLI in that checkout, with no cross-target or alternate compiler override.

Run the following **inside an already verified, time-limited BeforeExecution Windows job**. The inner fixture owns its children and waits for each exit; its spawn-then-assign fallback is not the outer containment proof.

```powershell
cargo test --offline --locked -j 2 -p wang-cli --test windows_process_text -- --exact win64_process_text_preserves_unicode_quote_rules_and_read_boundaries
```

The fixture checks that default build emitted a bin-aot PE with recorded retention and imports GetCommandLineW, GetCurrentDirectoryW and WideCharToMultiByte from kernel32. Reject any GetCommandLineA import before running that PE. A filesystem root may still need GetCurrentDirectoryA: this gate does not change or test that authorization path.

- Valid group: no arguments; empty, tab, space, quote, slash, combining and supplementary text; 1023 and 1024 ASCII bytes; an emoji at the old cutoff; one long mixed token. A separate raw tail includes quoted concatenation, backslash parity, doubled quotes and an unclosed quote. Compare the actual strings with fixed expected tokens for the source VM, the ABI2 archive after deleting its own temporary source, and the verified PE. This covers those vectors, not all possible raw command lines.
- Directory group: check the Unicode leaf, the native absolute path and the existing native path/value versus VM empty-path envelope distinction. This fixture does not force an OS size race, malformed directory, extended path, or policy-dependent long current directory.
- Native-only invalid group: try a lone high and low surrogate separately after a valid prefix. Each attempt exercises the Sys envelope and bare runtime failure in distinct invocations. Rust StdHost receives Strings; a Rust panic or CLI rejection is not a comparison oracle for malformed UTF-16.
- Record actual receipts and reaping from the same checkout; no broad suite, remote CI or unrelated runtime execution is part of this gate.
