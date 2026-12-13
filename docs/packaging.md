# Packaging profiles: server, app, lib

`wang build-lib main.wang` stores a bare entry and its sibling imports relative to the project root (the current directory without a manifest), not as machine-specific absolute paths.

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
`wang.pack.json`. It has two backends, selected by `--backend auto|native|vm`
(default `auto`):

- **native** — Cranelift AOT object + host toolchain link (`target: "bin-aot"`).
  Requires an MSVC / C toolchain on the build machine.
- **vm** — legacy runtime + embedded `.wanglib` payload bundle (`target: "bin"`).
  Zero toolchain; the program still runs on the interpreter.

`--no-plugins` compiles out the hot-plugin bootstrap for maximum gateway
performance. `wang build --target native` is an alias for `build-cpp`;
`wang build --mode lib` is a convenience alias for `build-lib`.

### Backend failure semantics

`build-bin` MUST NOT silently degrade from native to the vm bundle. The native
backend returns a typed `AotError`; only `ToolchainMissing` /
`ToolchainFailure` are degradable. An `UnsupportedFeature` or `Config` error
fails the build loudly. `--backend native` never degrades; `--backend vm`
skips native entirely. In `auto` mode a toolchain problem may fall back to
the vm bundle, with the reason printed on stderr. See
[`aot-cranelift.md`](aot-cranelift.md) §0 and §3.3.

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

VM bundles use an exclusively created staging file in the destination directory. Concurrent builds of `app.exe` and `app.bin` do not share a temporary path. A failed replacement leaves the previous destination intact.

- `server` and `app` currently produce the same executable shape. The only
  difference is the compile-time `WANG_MODE_*` define and metadata; the native
  window/GPU host is not linked yet. This is **not** a claim that desktop
  windowing works.
- `lib` is source-interpreted. It is not a native static library and cannot hide
  source from the archive.
- The vm bundle embeds the whole `wang` runtime beside the `.wanglib` payload,
  so its size tracks the runtime binary; it needs no compiler, linker or
  sibling runtime file at build or run time.
- `--emit-cpp` writes the generated C++ and skips the compiler; it also skips
  `wang.pack.json` because no artifact is produced.
- Cross-compilation still follows [`cross-compilation.md`](cross-compilation.md):
  Linux release binaries must be built with Rust musl targets.
