# Focused Windows gate

Use one offline invocation inside a pre-enrolled outer Job with a finite timeout and independent stdout/stderr drains:

```powershell
cargo test --locked --offline -j2 -p wang-cli --test watch_source --test watch_archive -- --nocapture --test-threads=1 --exact stopping_one_live_watch_drains_its_pipes_and_leaves_the_other_serving same_timestamp_dependency_edit_matches_a_cold_process cli_archive_watch_uses_content_and_keeps_state_through_rejection
openspec validate bound-watch-fixture-lifetimes --strict --no-interactive
openspec validate testing-runner --type spec --strict --no-interactive
```

Require all three names to run. Record each fixture Job's actual exit code, both EOF observations, Active=0 and empty issues. The finite pair must stop only the selected watcher and receive 22 after updating the independent one. The timestamp comparison uses a concurrently live cold control. Archive packing must finish naturally; the incompatible update remains rejected before the last version returns normally. Do not equate the expected stopped watcher's nonzero exit with an outer test timeout, or a missing receipt with a successful stop. No production CLI change, cross-platform result or injected OS failure is certified.

## Windows x64 result (first run)

Measured `00dadd86ba894c8266ae8a7e8f6bd93fda386404`, tree
`27759a8bdb48c0500af804186442cb6d1059f04d`. The above Cargo invocation
included `--message-format=json-render-diagnostics` before `--`. No separate
CLI build or retry. The three exact names passed (1 archive, 2 source;
12 other tests filtered out). The outer Job enrolled Cargo PID 49740
before resume; it returned 0 in 37,142 ms within the 420 s bound. Both
output pipes reached EOF and the active count was already 0 at exit,
at EOF and before cleanup.

| Fixture processes, in receipt order | Observed exit | Check |
| --- | --- | --- |
| 125532, 51808, 18244, 95616 | 0 naturally | Four independent archive packs. |
| 71232 | 0 naturally | Same watcher across `v2:155:1`, incompatible replacement rejected, then `v3:177:1`; returned on its own. |
| 76040, 83264 | 1 by requested stop | Cold control and source watch. The equal-length, preserved-mtime change gave `value=22` on both; reload reported one syntax hit and one miss. |
| 116388, 40080 | 1 by requested stop | With both live at 11, the first watcher acknowledged its private stop and disconnected both receivers. The second still published 22 before its own owner dropped. |

All nine inner receipts had `stdout_eof=true stderr_eof=true active=Ok(0) issues=[]`.
The four intentional stops used the private Job termination code; none
was a test timeout or a successful natural CLI return. Four pack metadata
files remained in the isolated scratch directory, not live processes.
The two scoped strict validators returned valid, rc 0 and empty stderr
(PIDs 103328, 102704); the first Job's transient active count of 1 at root
exit reached 0 by EOF, the second was 0 at both observations. Neither
required termination.

SHA-256 receipts:

- Cargo Job `49FF535DCA525A83D0AE25F2BB2A2049BBECDA84BCC709CE1DEE876206D55F0C`.
- Raw stdout `E1D6D58406EE93B68284BEC97952184E36371D1798099F5D0108B3565DFBA57F`;
  stderr including all fixture receipts `8D1DEF73A23E7108F7739A51AAA09EB534FFE8A7857D82EA015EA596DE2627B4`.
- Actual CLI bound in both test dependency files `602F1FCDD0B0872066FD501BA360F128029D6EF01404FCD182A574342A1D2D67`.
- Archive and source test executables respectively
  `BFB76110C4CA08C928F102B85095A04A5C4CA9079382910F9C92A290FD8922B7`,
  `8A4DCBFFBDE9D945BA9D1E5AF62EC58F07FEE9B3D106FB88B834EF8DC953770A`.
- Consolidated result `01137A3C8C9E27D5F444C951292479B8D514133DAE33DC8A6E634FED187C16A5`.
  Test names come from raw stdout checked against the three original
  filters, not the earlier artifact index's mislabeled digest field.

Scope: test harness only. This does not change production CLI startup,
prove a broader shutdown policy, or assert other platforms or OS faults.
