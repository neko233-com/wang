# Verification

Baseline ordinary source accepted 65 active modules and wrote an archive
that the same CLI then rejected. The new Windows CLI rejects the source
before writing an archive. An exact 64-module source/archive round trip,
a 64-module import cycle and 70 siblings all pass. Thirty-two focused Rust
cases and strict OpenSpec validation passed.
