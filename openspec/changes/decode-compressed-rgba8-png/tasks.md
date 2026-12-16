## Windows validation pending

- [ ] Validate the scoped OpenSpec delta.
- [ ] Verify .NET fixed and dynamic compressed fixtures on the Windows Wang VM, exact RGBA/alpha, byte and work bounds, and no partial output on length, integrity or filter failure.
- [ ] Rerun the two focused stored PNG controls; keep native and platform verification separate.
- [ ] Exercise both restricted source projects under `tests/fixtures/png-compressed-policy`: legacy works while explicitly denying zlib, compressed default rejects zlib, and compressed `--profile with_zlib` works.
