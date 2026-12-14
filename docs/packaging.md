# Packaging profiles: server, app, lib

`wang build-lib main.wang` stores a bare entry and its sibling imports relative to the project root (the current directory without a manifest), not as machine-specific absolute paths.

Wang uses one command surface for three delivery shapes. The profile is
explicit, recorded in build metadata, and never guessed from the source.

```powershell
wang build . --mode server -o build/server
wang build . --mode app    -o build/app
wang build-lib .              -o build/app.wanglib
```

## Profiles

| Mode | Output | Compiler / archive settings | Intended use |
|---|---|---|---|
| `server` | native executable (`build`) | Cranelift, default mode | Headless workers and services |
| `app` | native executable (`build`) | Cranelift, `app` in the manifest | Applications |
| `lib` | `.wanglib` source archive | interpreted, archive target `server` / `android` / `ios` | Business-code hot update |

`wang build-bin` accepts `--mode server|app` and records it in
`wang.pack.json`. It has two backends, selected by `--backend auto|native|vm`
(default `auto`):

- **native** — Cranelift AOT object + native link (`target: "bin-aot"`).
  Windows x64 can use the in-tree PE linker. Other targets need a suitable toolchain.
- **vm** — legacy runtime + embedded `.wanglib` payload bundle (`target: "bin"`).
  Zero toolchain; the program still runs on the interpreter.

`wang build` and `wang build --target native` force Cranelift for applications.
Use `--no-plugins` to omit the plugin bootstrap. A bundled host alone is not
evidence of working hot reload. `wang build --mode lib` writes a `.wanglib`.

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
  "target": "bin-aot",
  "source_files": 1,
  "entry_module": 0
}
```

A `.wanglib` build writes `<name>.pack.json` with `"mode": "lib"` and a
`"target"` such as `"wanglib-server"`. The manifest is metadata only; it does
not change runtime behavior.

## Current boundaries

VM bundles use an exclusively created staging file in the destination directory. Concurrent builds of `app.exe` and `app.bin` do not share a temporary path. A failed replacement leaves the previous destination intact.

- `server` and `app` produce the same executable shape with different mode
  metadata. Selecting `app` does not link a native window or GPU host.
- `lib` is source-interpreted. It is not a native static library and cannot hide
  source from the archive.
- The vm bundle embeds the whole `wang` runtime beside the `.wanglib` payload,
  so its size tracks the runtime binary; it needs no compiler, linker or
  sibling runtime file at build or run time.
- Native executables are not embeddable source files. See the [BlackEngine migration note](aot.md#consumers).
- Cross-compilation still follows [`cross-compilation.md`](cross-compilation.md):
  Linux release binaries must be built with Rust musl targets.
