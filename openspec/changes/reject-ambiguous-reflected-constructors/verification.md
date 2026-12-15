# Focused Windows verification: reflected class identity

Foshan x64, 2026-12-15. Tested source `766ace48602d4d4221c7006712a7d400f0583900`, tree `73a102f3103fe41b784256c42b5b293fa01e9078`. The reflection implementation is from `1aa70b275aa62317c9fb52a72ffe2e355aea4d31`, integrated after the initializer changes. No separate initializer rerun. All hashes below are SHA-256.

## Constructor checks

One offline, locked `-j2` build/test of `wang-core --test reflected_constructor_defaults -- --test-threads=1`; 5 passed, 0 failed/ignored/filtered:

- `reflection_class_may_have_defaults_but_must_not_use_void_as_typed_member`: existing default, required-field and generic rules.
- `reflection_new_rejects_ambiguous_literal_in_either_module_order`: both import orders, matching and distinct shapes, required field and generic template; one `E_REFLECT_AMBIGUOUS_TYPE` on the quoted argument.
- `reflection_new_resolver_uses_distinct_declaration_keys`: both key orders reject; repeating one declaration does not create ambiguity.
- `reflection_new_unique_class_keeps_its_checked_key`: the sole class's metadata key and default plan agree.
- `reflection_new_value_struct_is_not_a_class_candidate`: class plus value, value-only and unknown-name controls.

The negative cases exercised checking or the resolver only. No ambiguous Wang program was executed. No read-only metadata lookup, generic rehydration or general erased-type behavior is certified by this change.

## Positive consumer

One default `cargo build --locked --offline -j2 -p wang-cli --bin wang` on the same private target, without a runtime rebuild. CLI dependencies and all four embedded objects were verified. Six Types inputs matched the source marker. Compiler warnings were retained (3 core, 9 AOT).

Copied `tests/fixtures/reflect-distinct-classes/{main,left,right}.wang` into `probe/src`, package `reflect-distinct` version `0.1.0`, entry `src/main.wang`. Only the explicit left and right constructors and unique reflected Summary were used.

1. `wang run probe`.
2. `wang build-lib probe -o app.wanglib`; checked ABI 2 and all three archived names and source bytes.
3. Renamed all three temporary inputs and the manifest out of their original names. Ran `wang run app.wanglib` with fresh home/cache and only the archive in the cold directory.
4. After cold exit, staged an independent copy and ran `wang build probe --no-plugins -o native`. Verified three sources, bin-aot, no appended payload and an AMD64 PE32+.
5. Ran `reflect-distinct.exe` alone in a new directory.

Source, cold and PE outputs were the same 8 bytes: `17\n25\n0\n` (LF). Only the cold process wrote stderr: `[wanglib] installed reflect-distinct v0.1.0 (3 module(s), entry src/main.wang)` plus LF. The scoped `openspec validate reject-ambiguous-reflected-constructors --strict` passed once; the unchanged canonical spec was not rerun.

## Process and artifact records

All eight jobs were enrolled before execution, exited 0, drained both streams and reached Active=0 without forced cleanup. Core PID 118552 and CLI build PID 98784 each started with zero other heavy roots. Their budgets were 420 s; each of the remaining six had 15 s. Source 58168, link 126796 and strict 112288 showed 0 at root exit. Archive 113716, cold 107400 and PE 31900 transiently showed 1 then drained naturally to 0.

| Artifact | SHA-256 |
| --- | --- |
| Core/build receipt | BD0A4361B6876223433C380B352607B508112F80FDC4CDEBF6FE32FF1184018F |
| Core/build runner | 5821785EE63569572345C92F059356D4240C8373AC9226522E1482D4E179B111 |
| Test executable | 2D0FC6ED33058556B0691A43EBBE5DF41A3EBF8C85BCAE2FC19816D524DF70AC |
| Test dependencies | E29D6740D6179424D8A2B5CB97D7B9B04D84A521E2AB045496EB960AB693DE6C |
| wang.exe | 5A10EE385601378A9A50B55292866BB581BD02F38F03D502C21FE6F9C827ACE3 |
| wang.d | 9580FFC3F02FDA0A607DB741B5D4B076FB822AAEB102165337D9DD4D51CE3938 |
| FS object | C9DDB8DFDBA75BC725AE43CEB2F6BACB255284718FC29443D856DD7C6DF23183 |
| Types object | BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E |
| Types input digest | 859df20c7575c859a937619ed9a095f3063d61a0458143a2d37fbef0f6fa5ee7 |
| Sync object | EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942 |
| Log object | E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572 |
| Consumer receipt | 71FC842B44AF689B950727400BF87CE3F2512EEA6CB8500321ADA7FC87E0C8A4 |
| Consumer runner | 1237D87EB60D6590A931E4C5F94810CEA815C8B13C37BF4A1528BFC59F0CA4CF |
| main.wang | 4213D4FFF4AB82E9A3AAA5C843F80CA963DD0950C59E7F50F80AB6198F55F095 |
| left.wang | D809F7131369F953F327DCE7EB38B7A0A17DDD30292422AD3144CF5EA0837237 |
| right.wang | 7BBE3F868BB00875A026EDA4CA2C4CAA74D6C9FD7FC5ADB3513AEDC59C557342 |
| Staged wang.toml | F276AFF733CAF1D45760A58EEFC3A7617A0885BA7EA9936BFFFF53A49131D2CF |
| app.wanglib | 382F86DB02B90E709851AED77F8382168FDD593B279FFE0A1E661C977877370E |
| Isolated-source record | 1EA8244B78C9C7AF750CD046D2684FFF35BB2A687668F9A003D0E5DA0C91E689 |
| reflect-distinct.exe | AD9F5241DB47B47CF49F3BED22C514C7F3C35E92B990AFC4C3F234F3D1340D71 |
| wang.pack.json | 9305583955447A360C6F4A54217D7C9E11026450FA36EC0BA1D0BE93E927AC30 |
| stdout, each run | 14A2E167D099C8B6CF778C6CCF511D173852B1A4D732E8ECA4EDE7E6589DC8B4 |
| Cold stderr | 4998A97BF32D39968920171D6554CBC59EFCBEB6BCA641B1EDB19A46AA208D2C |
