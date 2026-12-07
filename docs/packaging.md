# Packaging profiles: server, app, lib

Wang uses one command surface for three delivery shapes. The profile is
explicit, recorded in build metadata, and never guessed from the source.

```powershell
wang build-cpp . --mode server -o build/server
wang build-cpp . --mode app    -o build/app
wang build-lib .              -o build/app.wanglib
```

## Profiles

| Mode | Output | Compiler / archive settings | Intended use |
|---|---|---|---|
| `server` | native executable (`build-cpp`) | C++17, `-O2`, `-DNDEBUG`, `-DWANG_MODE_SERVER`, linker dead-code folding (`/OPT:REF /OPT:ICF` on MSVC) | TCP/UDP/WebSocket services, headless workers |
| `app` | native executable (`build-cpp`) | C++17, `-O2`, `-DNDEBUG`, `-DWANG_MODE_APP`, same linker folding | Desktop clients; the define is reserved for the native window/GPU host |
| `lib` | `.wanglib` source archive | interpreted, archive target `server` / `android` / `ios` | Business-code hot update |

`wang build-bin` accepts `--mode server|app` and records it in
`wang.pack.json`. Its default path is Cranelift AOT (`target: "bin-aot"`), not a
`.wanglib` runtime pack; `--vm` keeps the legacy runtime+payload bundle.
`--no-plugins` compiles out the hot-plugin bootstrap for maximum gateway
performance. `wang build --target native` is an alias for `build-cpp`;
`wang build --mode lib` is a convenience alias for `build-lib`.

Every native or wasm build writes `wang.pack.json` next to the artifact:

```json
{
  "format": "wang-pack/1",
  "package": "hello",
  "mode": "server",
  "target": "native",
  "source_files": 1,
  "entry_module": 0
}
```

A `.wanglib` build writes `<name>.pack.json` with `"mode": "lib"` and a
`"target"` such as `"wanglib-server"`. The manifest is metadata only; it does
not change runtime behavior.

## Current boundaries

- `server` and `app` currently produce the same executable shape. The only
  difference is the compile-time `WANG_MODE_*` define and metadata; the native
  window/GPU host is not linked yet. This is **not** a claim that desktop
  windowing works.
- `lib` is source-interpreted. It is not a native static library and cannot hide
  source from the archive.
- `--emit-cpp` writes the generated C++ and skips the compiler; it also skips
  `wang.pack.json` because no artifact is produced.
- Cross-compilation still follows [`cross-compilation.md`](cross-compilation.md):
  Linux release binaries must be built with Rust musl targets.
