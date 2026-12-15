# Installed archive restoration: Windows x64 evidence

Measured detached source `3b1c2080c4e0e830b95840b031f59cf7bbdea949`,
tree `fbb1306b841cbf9b711ebaf0667feb43b2f450a7`, based on
`2dff403c061432b382219026e584c9aa03e5315b`.

```pwsh
cargo test --locked --offline -j2 -p wang-cli --test watch_archive archive_restore_live_image --message-format=json-render-diagnostics -- --test-threads=1 --nocapture
openspec validate skip-installed-archive-restores --strict
openspec validate hot-reload-modules --type spec --strict
```

One guarded, offline Windows MSVC build produced the actual CLI and
integration test together. The focused group passed 2/2 in 2.24 s,
2 filtered out and 0 ignored. Both scoped strict checks passed with empty
stderr. The four pinned COFF inputs were source-matched and not rebuilt.

## Actual outcomes

- `archive_restore_live_image_after_rejection_keeps_the_current_cli_entry`:
  real CLI process 77628 initially ran finite A and emitted
  `v1:101:1`. The well-formed ABI2 B had an incompatible hot field type;
  the VM reported rejection and did not enter B. The fixture restored
  the byte-exact A in the private directory, observed contiguous ordinary
  and hot counters across multiple polls, and saw no install notice.
  Distinct compatible C then emitted its real install notice, started its
  new ordinary counter at 1, reached 2, and exited normally in the very
  same process. The Windows test supervisor accepted natural root
  exit, closed streams and Job cleanup without forced stop.
- `archive_restore_live_image_supersedes_pending_without_hiding_a_real_install`:
  the real observer yields A after queued B. Before any B executes, its
  single slot is replaced, and the next actual VM root safe point keeps
  A's graph, state and count (value 11, count 0, no notice). Publishing
  B and then A after real installation produces 170/10 and counts 1/2;
  the retired first graph has no strong owner. A non-archive install
  then removes the prior archive identity, so A really installs again
  rather than being skipped (counts 3/4, explicit success notice).
  This controlled sequence did not rely on a polling delay.

The result is for the watched CLI's installed bytes, not a general
persistence/rollback API, authentication, a guarantee of observing
transient files, or a record or ABI format change. It does not cover
source watches, raw C exports, native plugin loading or unload, or
other operating systems. Natural exit of the CLI process and its owned
Job is not evidence of a watcher-thread `JoinHandle`. No default
worker policy or generic old-generation retention contract is asserted.

## Process and artifact evidence

All scoped roots enrolled before execution, exited 0, reached both EOFs
and naturally reached zero active members. The canonical validator had
one unidentified member at root exit, which went away without a stop.
The three root PIDs and the exact watcher PID were no longer present.
Three generated pack sidecars remained in the private scratch; they are
metadata, not archive content or process residue.

| Job | PID | Active at root → final | Observed / limit ms |
| --- | ---: | ---: | ---: |
| Focused Cargo | 89856 | 0 → 0 | 132201 / 300000 |
| Change strict | 18472 | 0 → 0 | 554 / 20000 |
| Canonical strict | 69260 | 1 → 0 | 545 / 20000 |

SHA-256 of retained files:

```text
C536F2DEB92397C5A285146C6B4A7093CC457C4E46B2F4531814B3CD14EDA40D  watch_archive.rs
7896B19C32ECD59E9CA5CB84FC5574030AF86F6E576402FB1319ADC58418479E  inputs.json
E1F2C13E6404D03740C74DB1478818627C69E0760599595311BB5153F451FCAC  runtime-objects.json
628DC543A185779F519DB39A75A1BDAE89F89A5572BCE4AFD2F7805CDBAFE07C  focused.ps1
B3F6D0FED47272335CA112526528E519020B988B3398C0033EB658A1F247B2FA  immediate-occupancy.json
D793E2A7E5391D82DF6AA933DA00C0E80972456C817277C1CF687B685CBE4BF7  artifact.json
34C7B85A033FA7AF01330926DDDC4B2191F9C47DA30898C908D55A669FA7F6C2  wang.compiler-artifact.json
8C6565E0B9C82E04DC889E45174439E43F86821CD23C3E0B1BBFBABC37A9E2A7  watch_archive.compiler-artifact.json
DBCC23728122F79933437F54EF161D0A78B00975D574F0684C343A3997447246  actual wang CLI PE
43D38B095CB37955DB0690A8551CCFBE1B560F0C91D3349D582CB03C41C531BF  wang CLI compilation-unit depfile
C7BA369A4C1E90B4C88DE4EEF84B74A0A91E77B5DB31AE76C56BE3695D45E520  watch_archive test PE
5207311347BCFC141933A8CB63204A98584E3D3C5B6380EE81859BDE1799DEC1  watch_archive test depfile
5A671F0C08A60BAD48693F34DF2C3C68B17352152DE1B0FDF2E06228AB817C27  wang_core dependency depfile
3E0A52071D5EAA5AFB15BB0A0448E1DAE536FCE52ACC22AB8FCA8E4F5845164A  focused.out
F786098512AA92EA6823E60B6AC3D5341D0EAFA3CCB7992F5FCE3C07EBC59283  focused.err
42EF85A8B425CEB20F22A4895DC4A299CC655C45190F1AADD547D16490DDD22E  focused.job.json
B83A6AF11560F43A0C7B6A9390B36C8D51E8EE304B8BF98AA7F1C9E3971F6844  change.out
53F6762079CB96007AE574104FFE0E8F0C243AF1C8FC83AA6E544013BF541428  change.job.json
F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB  spec.out
8B50659FB120CF60B21FB38AED94648EA78FBAD547812A7DB731464D0D29E9C2  spec.job.json
```
