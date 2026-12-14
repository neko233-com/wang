# Verification

NEKO233 Windows x64, MSVC Rust, .NET SDK 11.0.100, no network package restore. The smoke runs the checked-in C# wrapper in a real .NET process using the exact DLL path and real source archives produced by Wang CLI.

- An initial managed build exposed the nonexistent `Marshal.StringToHGlobalUTF8` call. After replacing only that allocation (before changing the hot route), the real DLL test failed: `bump: expected int 12, got kind 2, value 101`.
- `cargo build --locked --offline -p wang-cli -p wang-embed`: passed.
- `pwsh -NoProfile -File tests/embed-dotnet-hot-reload.ps1`: passed, zero C# warnings/errors. Ensured non-ASCII UTF-8 argument roundtrip. In one engine, v1 incremented to 11, v2 hot-loaded and incremented to 12, incompatible v3 was rejected and v2 incremented to 13, and explicit v2 cold load reset the value before incrementing to 101.
- `openspec validate preserve-dotnet-host-hot-reload --strict --no-interactive`, `openspec validate engine-runtime --type spec --strict --no-interactive`, and `git diff --cached --check`: passed.

No native layout, engine, Unity/IL2CPP, device or WebGL behavior was changed or verified.
