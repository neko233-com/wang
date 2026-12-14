# Verification

The prior CLI overwrote a pre-existing unrelated archive staging sibling
during an ordinary build. The fixed CLI built and loaded v1, replaced it
with v2, retained the unrelated sibling byte for byte, and left no staging
file. Three Rust writer tests passed including twelve concurrent publishers
to one path and a forced rename failure. Fourteen existing archive and
hot-reload integration cases plus strict OpenSpec validation also passed.
