# Windows VM: publication between completed conditions

Tested `37b9e888670c0e97441f3bd11fba45cbb88a9232`, tree
`82ebcd62a984e99b7ab20b1a92f9cc1008f9f1e5`, on
`c2d95c414d49812cb58d83fcbddb82cf617dc537`. Local Windows x64 MSVC,
2026-12-15 UTC. Fresh private target, test/dev debug 0, no Wang opt-ins.

```pwsh
cargo test --locked --offline -j 2 -p wang-core --test hot_condition_boundary --message-format=json-render-diagnostics -- --test-threads=1
openspec validate publish-between-empty-while-conditions --strict
openspec validate hot-reload-modules --type spec --strict
```

## Checked outcomes

One focused run: **7 passed**, zero failed, ignored or filtered, 0.01 s
test time. Three existing warnings were in unchanged `reflection.rs`
(41, 57, 162). Both scoped OpenSpec checks passed.

The host only queues a checked program in memory. The old `serve_one`
enters, prints **old**, calls the host, increments the retained count,
prints it and returns a Boolean. Its bound is three calls. The new
same-name function adds ten, prints the retained result and returns false.

- `completes_the_inflight_condition_before_starting_the_new_generation`:
  the active request finishes on the old code. Output is exactly
  `old\n1\nnew\n11\n`, with one commit notice, not a second old request.
  The old checked project expires after unwind; the installed candidate
  remains live until VM disposal.
- `rejected_library_preserves_service_until_the_following_offer`:
  the first offer is a valid checked library without application main.
  It receives one rejection and no success notice. The next request
  still completes on old code, then the replacement commits once:
  `old\n1\nold\n2\nnew\n12\n`. Both rejected and retired weak references expire.
- `a_retry_offered_during_the_first_rejection_waits_for_one_complete_condition`:
  the diagnostic sink queues the replacement. The VM does not take it
  again on first entry; one old request finishes before the new 11.
- `final_false_condition_leaves_publication_for_the_next_run`:
  the old run ends with count 1, zero commits and a pending candidate.
  The following run takes it and prints the new 11.
- `nested_and_named_loops_finish_the_whole_old_batch`:
  both non-root loops complete all three old requests. The named call
  returns 3 with the slot still pending. The nested caller prints 3
  before restart at its following statement. Both reach the new 13.
- `cold_initializer_does_not_take_the_offer_at_depth_one`:
  cold initialization completes three old calls with zero commits;
  the restartable entry takes the queued offer afterward.
- `nonempty_body_keeps_its_original_statement_boundary`:
  an offer from the last body statement does not displace the next
  condition. Two old calls precede the new 12.

The source gate reuses the existing restartable-main and depth-one
admission check, after checking cancellation on each reentry. No
cancellation was injected. These tests cover finite synchronous VM
calls, not an infinite loop, watcher timing, suspended frames, in-flight
workers, general resource unload, live external sessions or native code.
No CLI, whole-suite or cross-platform run is claimed.

## Process and artifact evidence

All three processes were enrolled before execution, exited 0 within
deadline, were waited, reached both stream EOFs and natural/final Job
Active 0 without forced cleanup. Cargo PID 25476 at 05:45:08.8936806Z
took 58,631 ms under 300 s, with no competing Cargo root at admission.
Strict change PID 13324 took 589 ms; strict spec PID 126940 took 513 ms
under 20 s each, both with empty stderr. Immediate Job active counts
after root exit were 0, 0, 1 respectively; the last count reached zero
naturally without attributing the transient member to any executable.

SHA-256 of the retained evidence. The PE is a Rust test harness.

```text
B4F53B7CA447A1B4FDB36EC7F5F164948006AB315EB62EF4E4F180800B55F587  inputs.json
21FC5B1F207E71A93E2186223071554EE742217E4DE544A97768C5D819DDA085  compiler-artifact.json
C85D3F64ECB6B4F0A2C503DA923821F08DEEFDAA01839F13A822B86E33C7F4A5  core-compiler-artifact.json
557C5F1A714943EF700B5CC1B836E97AA74A429369AD9390287D28C8B1A89048  core-deps.json
80E20C08E7887C4E8FE7C0E63B20DC629259CF7621111ACC0D3C068569D21D11  wang_core-23a887b8057c4a79.d
73516B126DCA6BE019C8D3EECB138915A141C063373715DF309AD1B428CF035A  artifact.json
91094531F864F1C245E71C8F40BB05C648DFB45B9A87B129A5D75CCCF0986DA5  hot_condition_boundary-f56ebb3f0ba20e59.exe
E992B6C851AA1053318E22D70E2F0ACBAD8854E1C22C1E157D678D17A48549FE  hot_condition_boundary-f56ebb3f0ba20e59.d
1048D6584F7155EC4CD043042CF05175B11644E9386DCEB677285EA6A949EE0D  focused.out
FA2DE359B157F4580804DA3AEF2BC2D60303B9ACBBBF8F4ECA87F9A4A0788215  focused.err
92A2C010F91E4D2083FB9C2207DF4A8DD04752BFB15AEDFF43663B0B586D9703  focused.job.json
BFF73D6C2BD33D43F80964BC353633CEBE342B4EE4CEBFAC274C8AC8A9881FBE  change.out
C2C6AD25407D30B50F610A19DD0F5B0E156FA6E0ADB01EDB351C451B381B4067  change.job.json
F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB  spec.out
45A515C0A772308BED3874FDBEEE87746E154B2289E4BF1B8FBFE7117A74C427  spec.job.json
```
