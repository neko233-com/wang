# Foshan · focused cold archive proof

- Base `5b7e7da874339edcfa04708467669c1f8cd80a10` with the new test.
  `cargo test -j2 --locked --offline -p wang-core --test continuation_archive`
  passed 2/2. Both cases run entirely in process; Cargo exited and was reaped.
  The first development draft used Assert inside the restricted continuation
  tail and was correctly rejected. The final fixture prints the observed
  values from the tail and checks completion and Arc accounting in main.
- Supplementary Windows x64 CLI from `4232372`, SHA-256
  `18D92CF70A2DDCBF92940DC32CC018C888821906C3DD458AEF23F35E40886836`.
  For each of the two source variants in the test, put the source in a fresh
  directory as `entry.wang`, run `wang run entry.wang`,
  `wang build-lib entry.wang -o sample.wanglib` and
  `wang build entry.wang --no-plugins -o native`. Replace the loose source with
  a failing entry before running `wang run sample.wanglib` and the native image.
  Both manifests recorded `bin-aot` and PE runtime retention; both files had MZ
  headers. The three executions per variant exited 0 with LF-terminated lines
  below. Only the cold loader printed its install banner on stderr.

| Wait order | Output lines | Native SHA-256 |
|---|---|---|
| completed then cancelled | `true / false / 41 / ordered and drained` | `428FC5CD0C54CD2283A98F9BDCD64DBDFB61AF4BD142D4BD268DA4F79229BCF9` |
| cancelled then completed | `false / true / 41 / ordered and drained` | `F317D977D6BF68A00B51784D65E6713B98290BB4FB88C0913BCA8574073C0B2B` |

Substituting `await true` at each original wait separately in the packed source
gave exit 1, empty stdout, `E_TASK_RESUME_UNPROVEN` and no install banner.
The CLI group used a 25-second deadline per owned child, with cleanup on failure:
12 owned processes, zero unreaped. No broad tests, other platforms or engine work.
