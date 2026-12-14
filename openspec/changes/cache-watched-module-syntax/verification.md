# Verification

On Windows x64 with the existing MSVC Rust toolchain, 29 integration tests
passed across parse_cache, stdlib_policy and hotswap. Tests compare cold
and warm program output, force unchanged modification time for a same-length
content edit, reject a changed interface and verify profile denial and memory
retention limits. OpenSpec validation passed strictly.

The built wang CLI was run with source watch using a real two-file project.
The process first printed 1. An edit of the imported source caused a new
two-module build to be published, and the same process printed 9 and exited 0.
This does not measure incremental type checking or native artifact cache hits.
