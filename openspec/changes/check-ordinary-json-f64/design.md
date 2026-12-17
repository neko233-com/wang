Reuse the source of truth for native float text: one trim, lexical scan,
exact-significand route, special-value classifier and provable exponent
extremes. Let the legacy string caster alone retain its previous approximate
fallback. The ordinary JSON wrapper reports a distinct unsupported-domain
failure when a fully valid decimal has no verified native result. For
example, `1e100` parses in the VM but must not become `1` in native code.

This native wrapper accepts existing finite JSON float slots and converts
ordinary signed integer slots with the existing numeric cast. It refuses
nonfinite float slots, which the VM's JSON constructor represents as null.
It does not change the ordinary JSON parser or native constructor itself.
The raw JSON float reader and ordered dispatch are not changed. No new
platform import, parser dependency or external ABI is introduced.
