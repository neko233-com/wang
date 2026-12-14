# Verification

The existing Windows hosted CLI reused a deliberately incomplete
synchronization object and failed to link an otherwise unchanged source.
After the fix, cold/warm hosted and default self-linked hello and fallible
task images passed. Replacing all three private runtime cache objects with
incomplete data caused all three to be rebuilt, their SHA-256 receipts to
match, and the final image to print its expected output. Two Rust cache
tests and strict OpenSpec validation passed.
