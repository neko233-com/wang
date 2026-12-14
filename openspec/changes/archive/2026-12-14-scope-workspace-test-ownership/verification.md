# Windows workspace test ownership verification

NEKO233 Windows x64, exact base `e39499a76b86df59bc4b2e06b4f16285be258469`, offline MSVC builds. Old CLI SHA-256 `9394B06E7ABA761BE09BB7EC07452D23D7283DA4B2AA69DCCAEF74F1E7F55CE3`; patched CLI `1A5A9B9CA71787795D711F4D8B666A1FDC808C1A95FE4E045589362F9367AB8C`.

Fixture: workspace member base `packages/app`; independent manifests for that parent and `packages/app/child`. Parent imports the child's ordinary local path package and both use their own lifecycle marker. Initially only `packages/app/child/tests/smoke.test.wang::child_only` exists; then add `packages/app/tests/smoke.test.wang::parent_only`.

| Actual entry | Old VM and native | Patched VM and native |
| --- | --- | --- |
| `wang test --all --strict -v -j 1` (native adds `--native`), no parent test | Exit 0; parent and child both green, same child test executed twice | Exit 1; parent is empty and fails, child runs once and passes; 1 ok/1 failed. Native reports zero parent files and one child PE file |
| Same command after adding parent test | Parent runs two, child runs one; three executions | One parent, one child; two executions, exit 0, no unsupported native files |
| `wang test --all --list-groups` | Parent includes `child/tests/smoke` | Parent no longer includes child group; each owned group remains listed in its own member |

Explicit child file, deliberately recursive plain parent directory, and plain read-only `wang-tests/1` result are byte-for-byte unchanged except any elapsed time. `wang check --all` still checks 2 members, with two modules in the parent and one in the child. Local-only `wang get --update` still resolves exactly the child and preserves both original lock digests: parent `4A9B32553F21869A6074E982BEE90252AD2B0141909756997A03AB9E8ED14A9D`, child `E6EBB0E2B50B3AA709EFC6027F217EB58C4D04F0739EA723F270EAC0C348293B`.

`cargo test --locked --offline -p wang-cli --test test_list --test workspace_test_owners -- --nocapture`: 4 passed. The tracked workspace test also verifies a same-prefix non-member subdirectory stays parent-owned, child continues after parent failure, parent on-fail hook remains live, and per-member function-filter behavior is retained. Strict scoped OpenSpec, canonical workspace/testing specs and diff validation passed. Native evidence is from default Windows test executables, not VM fallback. No network dependencies, global auth/lock change, or full/cross-platform run.
