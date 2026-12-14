# NEKO233 Win64: contextual integer operands

Base: `bc1e09e010e16a49c6a33e07b4baf511a419a6dd`. The isolated prior CLI was verified by SHA-256 `70CDABFA8B7359A759C5C20BAF2F38C14E931508A6BB7A0E1C50BFFA5F91D65E`.

- On the prior CLI, `sum(q, 1)` and `sum(1, q)`, with `q: int8 = 127` and a supported generic addition body, both failed with `E_GENERIC_INFERENCE` for source and default `build-bin`. Changing the literal to a local `one: int8 = 1` printed `-128` twice and exited 0 in both the source VM and a real Win64 PE.
- `cargo test --locked --offline -j 2 -p wang-core --test specialized_generics -p wang-cli --test specialized_generic_literals` passed 17 checked-core tests and one CLI test. The same fixture prints `-128\n0\n1\ntrue\n` in the source VM, a rechecked `.wanglib`, and the newly linked `bin-aot` Win64 MZ executable with a self-linked runtime receipt. Its Wang test covers int8, uint8, u64, both argument orders, signed negative literals, a generic predicate, a checked method, and ordinary unanchored defaulting.
- Core coverage pins one instance for equivalent literal positions, independent type parameter slots, the prior int32/int64 defaults, signed and unsigned bounds, and continued rejection of typed width/signedness mismatches and unsupported argument shapes.
- Strict OpenSpec delta and active type-system-generics spec validation, single-fixture formatter, and whitespace checks passed. The editor grammars need no changes because the syntax and tokens remain identical.

No changes to compiler output formats, ABI, emitter, runtime or archive identity. No whole-repository gate, cross-platform run, or GitHub Actions in this lane.
