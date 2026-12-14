# Windows verification

- Baseline `4b341e1`: the source fails checking because Math has no binary64 bitcast.
- NEKO233, Windows x64 MSVC: focused Rust float32 and float64 tests passed (3 + 2). The new Wang file passed all three cases in the checked VM and strict default native PE. Three existing remainder cases also passed per backend.
- Strict native build with `--no-plugins --prune=math` rejected the binary64 bitcast and produced no executable. The OpenSpec change and Wang formatting passed.
- This is Windows-only evidence. No release, held target promotion or new runtime ABI.
