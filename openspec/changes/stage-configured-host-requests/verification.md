# Configured Rust request publication: Windows x64 evidence

Measured source `16f9e8c0d00061c08cf5851b84456661f99f132d`,
tree `4dc9ea5aefc84f142d71b00ee813fcdd0fe9fead`, based on
`8b670cb49f2e5de6ec6cb0305400d7b0b3dcde63`.

```pwsh
cargo test --locked --offline -j2 -p wang-host --lib verified_requests::configuration_tests:: --message-format=json-render-diagnostics -- --test-threads=1
openspec validate stage-configured-host-requests --strict
openspec validate hot-reload-modules --type spec --strict
```

One exact local Windows MSVC run passed 3/3 (7 filtered, 0 ignored,
0.01 s in the harness). The Cargo target was independent; both launch
censuses found zero other Cargo roots. The prior unconfigured-host
test image, depfile and receipt were unchanged. Both scoped strict
validations passed with empty stderr.

## Checked cases

- `verified_requests::configuration_tests::configured_publication_keeps_both_halves_of_each_in_flight_request`:
  one stable service binds zero-based slots 0/2 to WNGR1 field IDs 7
  (int64) and 9 (bool). Both callers use unbound input 7 and virtual
  time 5. The old request has reached its actual nested Wang clock on
  its own thread while the owner commits new code and separately
  checked config. The v1 values are 10/true; the explicitly supplied
  v2 values are 20/false, with reordered and renamed fields. The new
  request finishes first with 252, then the released old request
  returns 22. The mixed results would be 1032 or 132 instead. The old
  graph is not retired while its frame is held; after the joined old
  call the weak check reports retirement. Both receive boundaries
  have an eight-second timeout and sends are nonblocking.
- `verified_requests::configuration_tests::wrong_config_and_stale_offer_leave_the_live_pair_intact`:
  a malformed bool in unbound ID 12, wrong record version and removal
  of an ID without its required reservation are refused before commit,
  with the valid old pair still returning 22. After committing the
  valid pair, a stale candidate prepared with bonus 900 cannot publish;
  the valid pair still returns 252. Dropping the unused prior lease
  separately releases its old graph.
- `verified_requests::configuration_tests::configuration_rejects_remapped_slots_and_does_not_coerce_types`:
  duplicate slots, wrong scalar kinds, absent numeric IDs and wrong
  unbound argument width or count are rejected at configuration or
  admission. No refused request runs.

The fixture supplies its own WNGR1 byte vectors. Publication uses a
separate checked data declaration and real exact decoder; the Wang
request does not see a record object. The graph retirement witness says
nothing about unrelated operating-system resources. No writable shared
state, user data migration, backfill, release or record authentication,
record layout/ABI, C/DLL/native unloading or full-platform behavior was
proved. This is one linked Rust host test PE, not a deployed product DLL
or an authorization for foreign modules or arbitrary host code.

## Receipts

All exact jobs enrolled before execution, exited 0, reached both EOFs
and naturally held zero active members on return. Their recorded roots
were gone and no forced stop or leftover test scratch was observed.

| Job | Root PID | Exit | Active at root → final | Observed / limit ms |
| --- | ---: | ---: | ---: | ---: |
| Focused Cargo | 126608 | 0 | 0 → 0 | 75393 / 300000 |
| Change strict | 88148 | 0 | 0 → 0 | 579 / 20000 |
| Canonical strict | 111220 | 0 | 0 → 0 | 547 / 20000 |

```text
4EE16274AF87972CA9D1BC1B1AA4FAE6A95F53700AE7D679D44BEA350EA7ABF8  configuration_tests.rs
00B7EA5DB09E241427BA63B1F72C8CAD8D3D3C60A6177F4AE893AE4D4BF462A0  request/configured.rs
74B1BB6237E18F0F3D39F06E0DB3D754EF541587ADC3535F6A35F6BA711E53BF  inputs.json
9F1389CEF871A9E7618C0A1785D81586FEFDDFFCD930C04EA990723AF1D725F1  occupancy.json
344E62FA82798B661F13F935AA2D9AF42EB54D03C7C7B9731425EBF0AD1482BF  immediate-occupancy.json
FD88C7D1B3A5732F9AC3A3819A019C08779E4483F42CEA9D462F80D804C01FED  focused.ps1
FF3AB95C18F349CC1263611BD3D5CCB5363E8880E69ADEDFD3CB7017B44EC289  compiler-artifact.json
5154CE026E3875B751D066331B6246D3D2881C179799F5DA3463346E9E227549  artifact.json
2F8A0A7675A3AC61D68E3A4E41CF976D40C19E0183E6C2FFCEFF9E8C5D6B54DE  actual wang_host Win64 test image
B7E71B9CB44D52AE9465B1FF97A4F228C5594CD47B92AFC2C0BACEE7D1885FD9  wang_host test depfile
93D9693726FD9EB844E2B3C0F14AE449E8A183C8F6B190F05AF9CC1DA8664C56  wang_core dependency depfile
A115250C4F19A9E970A7B68C43020B63F59F078635AE9B7A02951B624F2BC63A  focused.out
3932A5AF339B40EBDF4D3E27771DDA2B534B500AD7BBEB66C17954216FAD73B7  focused.err
2C07E88FEFCC77E2994D9929EB68B02BF4A6791FE552397E6AB0E8FBEA82A4D6  focused.job.json
8BF02EFF7071FCAB354F2F133B45DF7D6ED2BFE8E23F905F2FE6F3B9B7D537E2  change.out
778D095734644C81D8F6D23FB1F3B7EDFB02507B5C7CE1B7AB8C752721E7597F  change.job.json
F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB  spec.out
619E1ED2C33BC6AA608C145237234D044676CBE55325BC0E22E04817EB568A92  spec.job.json
```
