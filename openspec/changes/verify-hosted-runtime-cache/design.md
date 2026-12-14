## Decisions

The cache retains its existing input and option key. Check a normal nonempty
file against its SHA-256 receipt, then reuse it or rebuild in an exclusive
same-directory stage. Write the receipt only for a successful compiler output.
If artifact and receipt race or a device loses power, a mismatch is a miss,
never a corrupted hit. This is not signed attestation or complete compiler
toolchain identity, and does not cache the user's checked program.
