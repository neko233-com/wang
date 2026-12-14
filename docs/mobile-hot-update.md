# Mobile hot updates

Wang treats Android and iOS hot updates as first-class delivery targets.
The unit of delivery is a platform-tagged `.wanglib` archive, interpreted by the
embedded Wang VM. Business code can be replaced wholesale without shipping a new
native binary.

This path loads interpreted source; it does not replace machine code. An archive
alone is not an app or a device test. For each host, verify the target, load v1,
call it, replace with v2 preserving hot state, reject an incompatible update,
and call v2 again. Record Android and iOS results separately.

```powershell
wang build-lib . --target android -o build/android/game.wanglib
wang build-lib . --target ios     -o build/ios/game.wanglib
```

## Archive contract

`wanglib/1` headers carry a `target` field:

| target | consumer |
| --- | --- |
| `server` | server processes and `wang run` |
| `android` | Android host embedding the Wang VM |
| `ios` | iOS host embedding the Wang VM |

Old archives without `target` deserialize as `server`. Unknown targets are
rejected by `wang build-lib`. The target-aware reader `open_bytes_for` checks the header
before compiling source; on Android and iOS the platform also constrains the
generic reader. The desktop `wang_host_run[_watch]` entry accepts server
archives. The desktop CLI can still read known targets for development;
`app` is an internal VM bundle mode. Mobile packages reject DLL bindings,
`Ptr.*` and process exit. These checks are not a sandbox or a signature.
The watcher reports queued candidates, not successful migration, and joins
before returning to the host. The shared `ArchiveTarget` and `ArchiveConsumer` policy keeps the ABI-2 wire
and pack manifest values unchanged. Desktop Embed intentionally uses the same
general reader as desktop CLI inspection; the desktop native plugin is stricter
and accepts only `server`. Physical Android and iOS requirements apply before
an explicit Rust caller's requested target. Native compiler triples are not
archive deployments. This policy has focused Windows evidence; the other host
roles were tested as policy cases, not on their devices.

The archive is source plus metadata. It is not native machine code and does not
require JIT permissions. The host loads it with the same VM used by the
interpreter; replacement unloads the old module functions and installs the new
ones. `hot var` values survive when their types match.

## Host integration

Android:

- Build `libwang.so` for `arm64-v8a` and `x86_64` from this repository (the repo does not ship a prebuilt `.so` yet); integrate it as an app-owned native library.
- Expose a small JNI surface: `load(byte[] archive)`, `unload()`, `call(String
  function, Object... args)`.
- Keep the VM on a dedicated thread; never call it from the Android UI thread.
- Store downloaded archives in app-private storage and verify SHA-256 before
  loading.

iOS:

- Link a static `libwang.a` built for `arm64` (device) and `arm64-simulator`.
- Expose an Objective-C/Swift wrapper over the C ABI: `wang_vm_load`,
  `wang_vm_unload`, `wang_vm_call`.
- Load archives only from the app bundle or an app-managed container; do not
  execute downloaded native code.

## Platform compliance

- App Store Review Guidelines 2.5.2 permit interpreted code that does not change
  the app's primary purpose. Wang `.wanglib` is interpreted business logic; the
  native shell, assets, and platform APIs remain in the signed binary.
- Google Play's device and network abuse policy permits dynamically loaded code
  that runs in a restricted interpreter and does not introduce new platform
  APIs. Wang does not grant access to Android APIs beyond the host bridge.
- Every remote archive must be signed or hash-pinned by the host. Wang's loader
  does not execute native libraries from `.wanglib`.
- The host must provide a rollback slot: keep the previous archive and restore
  it when loading or startup validation fails.

## Boundaries

- `wang build-lib --target android|ios` tags and validates the archive; the JNI
  and Objective-C host bridges are application code and are not generated yet.
- iOS cannot download executable code; updates must stay within Apple's
  interpreted-code rules and the app's declared purpose.
- BlackEngine's existing Android and iOS player builds have **not** migrated
  to this VM host and do not run with the current toolchain. Migrate the
  consumer to a supported source archive/Embed or native boundary; do not
  use a retired exporter as a prerequisite. See the [dependency inventory](aot.md#consumers).
- The offline Wang Playground APK runs bundled WebAssembly in a WebView.
  It does not exercise the mobile VM host.
