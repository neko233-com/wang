## Targeted Windows verification plan (not run)

Use bounded, per-process Windows Jobs on the integrated candidate only.
Filtering the core groups does not exercise native cleanup by itself.

```powershell
cargo test --locked --offline -j 2 -p wang-core --test f2_direct_strong_temporaries --test f2_result_strong_temporaries
openspec validate check-direct-strong-temporaries --strict
```

Run the affected AOT IR tests and one new CLI build. Copy
`tests/f2-direct-strong-temporaries.test.wang` as `entry.wang` to a fresh
directory. Use `wang run entry.wang`, `wang build-lib entry.wang -o entry.wanglib`,
and `wang build-bin entry.wang --no-plugins -o pe`. Run the archive alone
from a separate empty directory with no loose source and execute
`pe/entry.exe`. Expect exit 0 and exactly `direct temporary observers passed`
on all three, with no stderr. Also check the existing ordinary task
invocation case for the fresh StrongCount calibration. Record native
temporary ownership balance independently of program output.
