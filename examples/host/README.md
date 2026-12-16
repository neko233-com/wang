# Windows x64 Wang host-session C SDK

This optional offline SDK packages the existing MSVC x64 `wang_host` library for an ordinary game loop with a caller-trusted `.wanglib` first package and caller-controlled updates. It is not the `wang_embed` SDK, a game installer, an automatic update mechanism, or a mobile SDK.

Stage only these four approved, separately obtained files in a clean fixed-drive directory: `LICENSE`, `wang_host.dll`, `wang_host.dll.lib`, and the standalone [wang_host_session.h](wang_host_session.h) from the exact source commit. The DLL and import library must be the matching products of the trusted Windows x64 MSVC `wang-host` build. Do not add outputs, logs, game data or credentials. Provide an independently approved JSON input manifest with exactly `format: "wang-host-session-sdk-inputs/1"`, `source` (full lowercase Git commit), `version` (three numeric components), `target: "x86_64-pc-windows-msvc"`, numeric `abi_version: 1`, and `sha256` (the four leaf names with uppercase SHA-256 digests). Supply the independently approved manifest digest separately.

```powershell
pwsh -NoProfile -File scripts/package-windows-embed-sdk.ps1 -Flavor HostSession -InputDir C:\stage\host -ApprovedInputs C:\stage\approved-host.json -ApprovedInputsSha256 $approvedDigest -OutputDir C:\stage\out
```

The opt-in package writes only a new `wang-host-session-sdk-VERSION-x86_64-pc-windows-msvc.zip` with an embedded `wang-host-session-sdk/1` manifest and reports a `wang-host-session-sdk-result/1` digest. It checks the exact roster and digest pins, the AMD64 PE32+ DLL and its exact eight named nonforwarded executable exports, and matching AMD64 named code imports (not ordinals) and strict ASCII export-name ordering. The session header intentionally declares only the five session functions; the three existing host DLL exports are not new SDK declarations. This is static packaging validation, not DLL execution, proof of C calling semantics or an attestation of build provenance; use the independently approved trusted build and separate verified C consumer evidence before distribution. Do not substitute the static library, ARM output, a forwarded-export wrapper or the Embed SDK. Nothing is signed or published by this command.

Only enable this route explicitly. The original default Embed flavor retains its prior file roster, manifests and output names.
