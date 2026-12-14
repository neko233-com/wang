## Why

The Windows product used the active code page for both incoming arguments and the displayed working directory. The argument tokenizer silently stopped collecting a token at byte 1023, and the directory reader could return a successful prefix after a size change. Valid non-ASCII data and quoted empty arguments must not depend on a machine's locale.

## What Changes

- Read a Windows product's command line as UTF-16, omit only the executable argument and apply Windows quote and backslash rules to the remaining text.
- Read the current directory with bounded wide-character allocation and retry. Publish only complete, strictly decoded strings.
- Preserve the existing bare argument array, Sys envelopes, standard-library wrappers and signal errors without substituting characters.
- Check actual process arguments, default PE imports and current-directory display against a source VM and source-absent ABI2 archive for valid inputs. Probe malformed native input separately.

## Capabilities

### Modified Capabilities

- `stdlib-fs`: read-only Windows process text on the standalone product.

## Impact

Only the read-only ingress in `runtime_types.c` changes. Rebuild the Windows x64 types object and re-embed it before running the new integration test. This is not a change to permissions, filesystem root, traversal, deletion, working-directory mutation, environment, process creation, or other targets.
