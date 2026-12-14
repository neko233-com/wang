# Focused Windows verification

Use an empty caller directory with `ws/wang.project.toml` containing `[workspace]` and `members = ['.']`. At `ws` and `ws/apps/child`, use `wang.toml` packages named `sample`, entry `main.wang`, versions `1.0.0` and `2.0.0` respectively. Give each main function an inert string literal identifying its version.

1. `wang build ws --all --mode lib`
2. `wang build ws --all --mode lib -o out`

At 77dd68a on Foshan, both commands exited 0 with two successes. The first wrote `build/sample.wanglib` twice; only version 2.0.0 and its sidecar survived (archive SHA-256 `35F625DE53F23F83B5F98667CBDC7F99131B6D9D0493276AF35FC53CE9B4A476`). Explicit slots preserved both versions (root SHA-256 `733E47F14FDA009DC9DAED1BF95E1D7B8ACD8D886110E7E216E365E6553532B2`).

Expect a library and matching `sample.pack.json` under each member's `build/`, byte-identical to the corresponding explicit slot. Inspect `package_version`, not the toolchain `version`. No archive execution is required.

Focused checks: `cargo test --locked --offline -j 2 -p wang-cli --bin wang workspace_target_tests::` and `openspec validate isolate-implicit-workspace-libraries --strict`.

Focused result on Foshan: strict validation passed. Seven workspace tests passed (23 unrelated cases filtered, none ignored). Both same-name archives and sidecars matched the corresponding single builds byte-for-byte. A non-directory child destination failed before the first member's missing hook or any output; duplicate and out-of-root canonical members were refused. Explicit slots, single-member and default binary/Web routing were checked without executing any Wang program. The bounded Job was reaped; the existing CLI digest stayed unchanged. No native link was needed. The integrated CLI check remains a separate gate.

## Integrated Windows receipt

Code 091abeef1540af26edc15aee7d92af9411f53877, CLI SHA-256 91B8639CCBDF9FD0307B05DEDFD9BCB981DCD015CB79E3E7CAFBB18EA975B3F6. Actual implicit workspace build and build with explicit output both succeeded. The two identical package names retained separate versions 1.0.0 and 2.0.0. Each member-local archive and sidecar matched its explicit output bytes. The caller directory remained free of shared build/sample artifacts. No generated archive was executed.
