# W204: Publish a pinned partition from the CLI and inject a VM clock

Foshan verified commit `9dcda466bf687170843cb41d58bfc2bdbc4bc161`, tree `7826645cb9a8312317802dd6e5fa940a7cfa91c5`, on Windows x64.

## Publish-only resource partition CLI

The normal [resource-partition-revision command](resource-pack.md#publish-an-externally-prepared-candidate-from-the-cli-windows-x64-msvc) ran twice. The successful case reported one JSON result and added exactly the pinned 264-byte index, taking the fixture from 1,136 to 1,400 logical bytes. It did not open a sibling, page or shard payload. With the correct pin and a corrupted incumbent at the candidate key, the command refused with empty stdout and did not replace or alter the incumbent. The command uses a caller-prepared index; it does not generate candidates, select a current index, activate a revision, or guarantee crash or power-loss recovery.

Both processes exited naturally with both streams at EOF and zero active Job processes. Cleanup verified the removal of eight known files and seven owned directories. No intermediate physical disk peak was measured. CLI summary SHA-256: `12C024D91C8A8391EB7743B2954973DFEC1E5CA46DDE78A4CA47C276F99606D8`. Cleanup: `11190752219E0E68A0D0616580616188A4D9C7379B49636A51F107B033AF04A8`.

## Hosted VM monotonic clock

The original Core integration selector `injected_monotonic_clock_is_shared_by_time_and_sys_and_isolated_per_vm` passed once (PID 114176). An injected clock supplied `Time.NowUs` and `Sys.OsMonotonicMs` in their respective units; testing four frames in two VMs verified independent elapsed clocks and a backwards wall-clock step. The default process-wide origin is unchanged. The case used no sleeps or fixture files; the existing Sys initialization can still look up directory metadata. It does not test scheduling, deadlines, wasm, native compilation or standalone AOT clock behavior.

The process ran in a one-process Job, exited naturally with code 0 and empty stderr, and was reaped with both streams at EOF and zero active Job processes. Its verified empty working directory was removed. Clock summary SHA-256: `8F0D636A2597F9E4788F0C2C06FBF27B8440DAC86B75C93EBB1F04534D4F0DAB`.

No full regression, GitHub Actions, or formal platform acceptance ran. Overall estimate remains 79.30%; complete foundation contracts remain 7/25.
