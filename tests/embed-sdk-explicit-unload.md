# Win64 C SDK explicit unload and reload

This fixture complements `tests/embed-checked-abi.c`, which links the SDK
import library but does not unload the DLL. It uses the same public v1 header
and no Wang import or static library. Run only on Windows x64/MSVC.

Use the exact four inputs admitted by
`scripts/package-windows-embed-sdk.ps1` and the resulting SDK ZIP manifest.
Extract the published SDK into a fresh, owned, fixed-drive directory
(`$Sdk`). Verify the manifest's source and hash/length of the extracted
`wang_embed.dll` and `wang_embed.h` against the approved package. Admit only
these files from that ZIP at their exact paths, with no reparse points or
extra DLLs. Keep the DLL open for read with no write/delete sharing during
the observed run. Never substitute a user-installed DLL or app.

From the pinned x64 MSVC environment, let `$Cl` be the approved compiler,
`$Source` the exact absolute path to this checkout's
`tests/embed-sdk-explicit-unload.c`, and `$Scratch` a separate fresh owned
directory. Prospective compile arguments (one compile, 60-second cap):

```powershell
$compileArgs = @(
    '/nologo', '/std:c11', '/W4', '/WX', '/MT', "/I$Sdk"
    "/Fo$Scratch\embed_sdk_explicit_unload.obj"
    "/Fe$Scratch\embed_sdk_explicit_unload.exe", $Source
)
& $Cl @compileArgs
```

Qualify the actual output before starting it. The fixture must import no Wang
DLL; it resolves only the required public names from the exact DLL it loads.
Use the existing bounded Windows owned-process gate to start this one held
executable before execution, with closed stdin, a fresh empty working
directory, and a ten-second cap. The sole argument is the owned absolute SDK
DLL path:

```powershell
& "$Scratch\embed_sdk_explicit_unload.exe" "$Sdk\wang_embed.dll"
```

Pass only on natural exit 0, physical stdout and stderr EOF, no live owned
processes, empty stderr, and exactly the ASCII line
`wang embed SDK explicit unload/reload: ok` (one LF). That means the same
process opened the exact module twice, refused an incompatible version
without altering the live engine slot, verified fresh program and callback
state, returned a counted string containing NUL, read and released a real
handle, shut down each engine, and observed the loaded module disappear after
each FreeLibrary. No prior API pointer or engine token is used after unload.
This does not qualify arbitrary plugins, static linking, other platforms, or
unloading a library that is still in use.
