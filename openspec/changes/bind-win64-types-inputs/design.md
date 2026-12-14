## Inputs

`crates/wang-aot/build_support/windows_types.inputs` is one ordered list, relative to the crate's `src` directory. It covers `runtime_types.c` (including the marker definition), bytes, compression, JSON, ownership and server code. There are no additional local transitive includes in these six Windows freestanding inputs. Update the list whenever adding one. The separate POSIX block and hosted system headers are not freestanding inputs.

For each line, append a little-endian u64 filename byte length, the UTF-8 filename, a little-endian u64 content byte length and all original file bytes to a single SHA-256 stream. Prefix the 64 lowercase hex digits with `wang_types_input_v1_`. No host path, clock, git metadata or EOL conversion participates. The build script tracks the file list and all listed inputs, then checks the selected COFF symbol definitions, not a byte substring. Unreferenced /Gy marker code is not a root of the self-linked PE.

## Publication and limits

The script reserves a stable, same-directory non-object staging name with CreateNew. An occupied name is refused, not removed. The compiler writes only to that file. A nonempty result and matching input markers before and after compilation are required before replacing the canonical target. The ordinary full script uses the same types path. `-TypesOnly` excludes `-Force` and bypasses all unrelated lanes and the stack-probe merge.

Regenerate on the matching checkout when changing branches or reverting. An existing incomplete build still warns. Old manual objects without the marker must be regenerated; no generated types asset or receipt is checked in. This detects stale inputs, not tampering, a compiler version, flags, races with other writers or freshness of other lanes. Do not build concurrently into the same asset directory.
