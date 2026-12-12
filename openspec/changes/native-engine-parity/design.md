## Context

The compiler rejects ptr types even before reaching its partially implemented runtime functions. The gate must exercise actual machine code, not count a skipped Vulkan path.

## Goals / Non-Goals

- Windows x64 Cranelift only; no claim of new Android or Apple ABI coverage.
- Preserve interpreter semantics for supported inputs. No generic dynamic code generation, no new FFI surface or language syntax.

## Decisions

- Represent ptr by its native address, distinct from managed values. Emit typed indirect call signatures and check null. Use the existing loader and track owned buffers. Verify in-process allocation reuse and rejection paths in subprocesses.
- Route logging to log_runtime.c and host FS calls to existing runtime APIs, not to shell scripts. Fail compilation for unsupported forms.
- No interpreter fallback or test deletion. Compile the CLI after rebuilding the runtime objects.
- The full URP executable used relocation RVAs [0x84000, 0x88600) with imports beginning at 0x88000. Put .reloc last and derive its size and SizeOfImage from the encoded blocks, not a fixed 16 KiB reservation. Preserve fixed-base PE semantics.
- Keep directory tests repeatable: filesystem fixtures may leave links to their parents. Inspect each directory entry without following links. Reject ancestor loops on interpreter path resolution while preserving lstat.
- The C++ logging sample exposed a second path: mixed-case builtin names bypassed filtering and pattern output dropped structured fields. Normalize severity before ranking and append compact fields to the same record used for console and file.

## Risks / Trade-offs

Raw external pointers are trusted FFI, not a sandbox. Calls match the declared ABI; pointer liveness outside owned buffers is a caller obligation. Device absence is not positive evidence. Keep per-feature checks alongside the whole engine run.
