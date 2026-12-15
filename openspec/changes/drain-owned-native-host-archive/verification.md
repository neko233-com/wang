# Owned Rust archive host completion: Windows x64 focused receipt

Measured source `91059bf32fdef653c5ee075eabc0b13a57b95807`, tree
`796c405c92b87bf9fdbeddaaf3e051ac77398992`, direct parent
`e2cc28ceb2c67f6c2f490d38b1107e1b2f44e14d`.

```pwsh
cargo test --locked --offline -j2 -p wang-host --lib owned_tests:: --message-format=json-render-diagnostics -- --test-threads=1 --nocapture
openspec validate drain-owned-native-host-archive --strict
openspec validate hot-reload-modules --type spec --strict
```

Windows MSVC ran 4/4 in 0.26 s (0 filtered) with a fresh isolated Cargo
target, no Wang environment overrides, and no other Cargo root at
admission. A PowerShell wrapper syntax preflight was corrected before
any child started; there was only one Cargo run. Both exact strict
validations passed with empty stderr.

## Actual trusted archive host cases

- `owned_tests::owned_archive_once_finishes_real_worker_after_successful_main`:
  a fresh checked ABI2 server archive ran through the opt-in Rust entry
  and returned 19 from a legitimate task. At least one real worker was
  joined without panic and no watcher was started.
- `owned_tests::owned_archive_watch_publishes_real_replacement_then_joins_watcher_and_workers`:
  the production first open decoded the old archive and seeded its
  fingerprint; the fixture then replaced the private file before the
  shared owning run started. The real watcher queued the update. The
  same VM returned 37 (old hot value 12 plus new worker output 25),
  not the bounded old entry's 91 or a cold restart's 125. Its actual
  watcher joined and at least one successful worker join was recorded.
  The queued log alone is not evidence of publication.
- `owned_tests::owned_archive_cold_worker_refuses_before_any_admission`:
  the checked indirect launch was refused in this new cold role with
  `E_OWNED_ARCHIVE_INIT_WORKER` and “launch it from main.” Status was 3,
  no watcher started, no worker handle was joined, and the attempted
  worker's output did not appear in either stream.
- `owned_tests::owned_archive_cold_fault_reports_original_failure_before_empty_shutdown`:
  an independent checked cold initializer produced its original
  “owned archive original cold fault” diagnostic; status was 3,
  the watcher did not start, and its worker receipt was empty.

This is a linked Rust-host Win64 test harness, not a deployed DLL,
public C entry, native machine-code/ABI exercise, or authorization to
unload a containing DLL. It does not prove existing/default cold paths,
foreign threads or endpoints, TCP, FFI, callbacks, caller TLS, forced
cancellation, or full generation overlap. Synchronous initializer
effects are not rolled back by this worker-admission check. The legacy
C route did not run in this group and keeps its prior policy.

## Process evidence

All three bounded Windows Jobs enrolled their root before execution and
reached result 0, both EOFs, and Active=0 naturally. Their original
root PIDs did not remain; no stop was needed and the test scratch held
no surviving fixture files.

| Job | Root PID | Exit | Active at root → final | Observed / limit ms |
| --- | ---: | ---: | ---: | ---: |
| Focused Cargo | 95368 | 0 | 0 → 0 | 90941 / 300000 |
| Change strict | 74668 | 0 | 0 → 0 | 537 / 20000 |
| Canonical spec strict | 49924 | 0 | 0 → 0 | 476 / 20000 |

Retained SHA-256 (the PE and dependency files are tied to the actual
Cargo compiler artifact, not an aggregate build-directory guess):

```text
D5698B49B972ED4ADF52052DEAB1BD81739B74B172268104D801E4DFF93B269C  inputs.json
6867CB2A4836050E3BB861B54CEFA401B20F4AE44B380312EFC9C2DE6CD98864  compiler-artifact.json
0E1D5C1C6219241D6642A57A414A73C1789901C94EBC3F35862425702C9D0D8B  artifact.json
C5FEBD3490CD61366C20724E2C6C83ED66B2085857EE4339B3686E0766E93746  wang_host Win64 Rust test image
FBEF72020F400AEC098ACFEAE67370344EC62110D575F98AA22B2E5576A15323  wang_host test depfile
F27A3A971677557A125F96A4FE483BBE3C3467E427ABD3925220D84B4524FF46  wang_core compilation depfile
E14983ACF4CB368BB3B3684D6C7D490F13C263B8D9089E38EA9259A8A6158139  focused.out
BA9C35BCF8390489C6F4166DC984E58B44E6CA9BE139A25AF15FE1AE21BE425A  focused.err
DEB3969BC3BE69BFAF02FD8CA5B9F497C4078165FACB256BD1468C7E085748D7  focused.job.json
AB5C45A94C8F38C5237FF8A76D426B2AE466EB4C2ADBA92B562A170D1F424CE4  change.out
EF68CB606FBB877C9D3CCF568A81F96D4C89D5E798814F600409DD059BE1A7D9  change.job.json
F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB  spec.out
A980CB67776293A88818086E9DF3C9972188F90D02B6E703863AC1861D383ADE  spec.job.json
```
