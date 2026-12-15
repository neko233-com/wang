# Nominal probes: Windows verification

Foshan x64, 2026-12-15. The core group and CLI ran on **different revisions**. The checked resolver, compiler and builtin probe sites, controls, three source files and change specification were identical. No native lowering, generic reification, metadata lookup change or persistent cross-project identity is claimed.

## Core checks

At `3af30547e648376258c029c9244d620c36d4a1aa`, tree `4a10cb2311768859ca050673035e540e6e40d2f0`, the 13 paths from `814ccde7fb56eb8785c124bc84789c1153aa41cd` and 31 other baseline changes were disjoint. One locked, offline `-j2` run of the `reflection::type_probe::tests::nominal_probe_` filter passed 5 tests, 114 filtered out. Existing unused-item warnings: `fixed`, `merge_into`, `export`.

- Both import orders rejected class/class, interface/interface and mixed short-name collisions at the literal target span with `E_REFLECT_AMBIGUOUS_TYPE`. Computed selectors were verified directly through the same resolver, before choosing a receiver. No ambiguous query was executed.
- The actual class and implemented role keys distinguished identical shapes. Duplicated `string` and `Channel` declarations did not override the intrinsic selectors. The inferred class's private key was not the template key; no interface was invented and no generic handle crossed an erased boundary.

## Three-source consumer

The shared CLI at `e58ed177748dc04bd1baeba47355d0a6fe0b25d2`, tree `2ea4f8a3a1c3be392b782c21841b0c858bd5b672`, used the normal Windows runtime inputs. The first wrapper stopped **before starting any Job**: it expected aggregate paths in the CLI-only dependency file. The corrected preflight separately verified this unit, Cargo's matching compiler artifacts (`fresh: false`) for the core and CLI, the actual core rlib and its unit dependencies, and the aggregate dependencies beside the binary. No rebuild or test retry.

Staged `tests/fixtures/reflect-nominal-probe` under `probe/src` with a local package manifest. `wang run probe` exercised two distinct same-display-name orders, both declared roles, a unique class, a missing selector, wildcard and intrinsic tags. A normal string and real channel matched their labels; the same-named user objects did not. `wang build-lib probe -o app.wanglib` produced a server ABI 2 archive with exactly the three source names and byte-matching contents. All staged loose inputs, including the manifest, were renamed out of use. In a fresh home and directory containing only the archive, `wang run app.wanglib` produced the same three bytes (`42` and LF). Only the cold run wrote stderr: `[wanglib] installed nominal-probe v0.1.0 (3 module(s), entry src/main.wang)` and LF. `openspec validate resolve-nominal-is-type --strict` passed.

All roots were enrolled before execution, exited 0, reached both EOFs and drained without forced cleanup. Core PID 87340 (420 s limit) and source PID 30552 showed 0 active at root exit; archive 93904, cold 117484 and strict 9808 briefly showed 1, then 0. Each consumer/strict Job had a 15 s limit.

## SHA-256 evidence

| Item | Digest |
| --- | --- |
| Core receipt | 4ACBBECA0F104FB9F64402961382C0733BE70E38E68471444F543A9ECC7EE2CF |
| Core test executable | 5F44BE09841210C4D955883450A44C513F9EC17BA66FD692D0A84D3CAF29F835 |
| Core test dependencies | 0CD4B7F4CAF95BFC82A545C9D0AE16FAB09496457FD38C29F40D4A60BCF3D014 |
| Shared CLI build receipt | A7FCB348978280CD35F5C3E86DE1D9034879E69517F68F90D310C8873F515151 |
| CLI | 497951043846471DBD64155191798AB6B72027169FBEC926D9AEBCCF0D428A72 |
| CLI unit dependencies | 5A6BA117FDC97CA23154EAE98BCE672DECEDB4C51153B87CE810291D2CBCEEB1 |
| Core rlib | 2D4111E3901FBE9665D84E03E2990461590D59EDBDEA559340B2FE82837F7B53 |
| Core unit dependencies | 1D47C915A4EE089DD218AA7CEDCF94F1A0410F150BCC5C6F1D906223E805AD3B |
| Aggregate dependencies | AA45BBE88326A0D2C07F04EA1C6D6A55A97CA50BB45F6C9437F0B93EBB27BA70 |
| Initial preflight / producer lineage | 3680A3A4B8C2981E2D11B05C598FBDBD522D3B6635C96628B11EC8ACEDD986D7 |
| Corrected runner | 280A7397E283D7A269FC86517A8CEFAFD44CA25F6CAD58C9B4222F0DF498F05E |
| Consumer receipt | 10AD59ED9E191388516F4B04515E2C891AFC27D1A26B8D04B9C9FB3008F89986 |
| main.wang | 15FD25386E2631B0E67879A3027F30839566793C4F928102534BB7BC5FD3A706 |
| bids.wang | B2C4F05CD8D5AD461BC251CC223ED31C9E2B8D9D844512772ECABA2C19A28A63 |
| asks.wang | 407D18F5DF76980A22785760EEB0BC0BB1BF0D2FE63127359AA712123A85B3DD |
| Archive | BE90B45B966B7CDB90D69E5E227D8F2E7E698E1CB8F04FBFDDB1C9D19D4AC405 |
| Isolation evidence | B1F965BF0A3EAB760972911EB6C6020D8B55F3E62879D2A56C53B91573BAA9EC |
| Source and cold stdout (each) | 084C799CD551DD1D8D5C5F9A5D593B2E931F5E36122EE5C793C1D08A19839CC0 |
| Cold stderr | 5E21BD2C8F57507B942422A36EB2179008719B8F4DB4EDD9B713C87115A1ECDE |
