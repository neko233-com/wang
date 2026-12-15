# Windows checker receipt

Measured source `8329eadf5009944510dd64249ce3e9150f88b154`, tree
`d21ace04add6d798e987ac0cca9130c63c7ed3b2`, parent
`a76cebf7ca69bfb9a14ef13f9974abf2e9bdb79e`. Windows x64, fresh private
target, Cargo locked and offline, dev/test debug 0, no WANG_* overrides.
The dependency file includes the checked-in `tests/f2-global-interface-read.test.wang`
source. All Wang text was **checked only**, never executed.

## One focused run

`cargo test --locked --offline -j 2 -p wang-core --test global_interface_store --message-format=json-render-diagnostics -- --test-threads=1`

5 passed, 0 failed, 0 ignored, 0 filtered. Cargo exit 0; stderr retained
three unrelated unused-code warnings in reflection.rs.

- `actual_store_and_selector_determine_the_read`: both a literal argument
  and a zero-argument selector reach the selected implementation, with the
  exact initiating span, reader and required slot.
- `receiver_read_still_precedes_the_selected_method`: the not-ready
  receiver wins over a later read in the method.
- `safe_rebinding_and_an_independent_slot_keep_their_own_targets`: initial
  identity is not reused; neither a later rebind nor a different slot
  inherits the first dispatch.
- `lexical_shadow_and_short_circuit_do_not_publish_a_store_edge`: no
  root edge for a local rebinding or skipped call.
- `opaque_prefix_field_or_argument_ends_the_proof`: an earlier call,
  computed field or computed argument does not grant the extra edge.

The proof covers complete, checked, literal-field class construction only.
Ordinary missing fields fail checking; the constructor plan does not invoke
a missing-field initializer. Hot migration defaults, arbitrary dynamic
effects and runtime concurrency are not covered.

## Specification checks

- `openspec validate check-adjacent-interface-initializers --strict`: valid.
- `openspec validate language-core --type spec --strict`: valid.

Each tool was enrolled in its own Windows Job before execution. Cargo
(PID 30624, 300 s limit) and the change check (110540, 20 s) had zero
active members at root exit. The canonical check (88116, 20 s) had one
unidentified member at that instant, then drained naturally. All three
roots exited 0 with both streams at EOF, final Active 0 and no forced stop.

## SHA-256

| Evidence | Digest |
| --- | --- |
| Checked inputs index | `44B3EC6B6C41BDE2CFF3D631BAF6C7E975F0C3C09EB48FD2A3ADC0E6CF1BC4C0` |
| Compiler artifact JSON | `904F5C959BA8A2E106CF12E568E0D39C910516F6B8DB60758397F1E5A103326F` |
| Artifact and cases index | `1FB525B15BCB706CEDE04D0C0DCAEF1337C05FD554E808BBAB2AC74E56AE3637` |
| Rust integration test PE | `3DEF764164CC2B6BE38FF3D385D16A43543AD3573C1426735E9E6CA3C8343246` |
| Integration test depfile | `E57B785E7DB83101952B31601C010D786D22506B6D95015EEC04E189DDD71373` |
| wang-core rlib | `52CE1EB45723A4D06919B2A91CC5A8E7B9615D9E1E305E425AB327CDF7588196` |
| wang-core depfile (includes checker/initialization.rs) | `C5DDC73DA4800ADD83268818C27FBE0512136445CF58EFDDEB4910E81256881A` |
| Cargo stdout | `024DC1079C24B44A88A97F62B5C908936CDED121D00C72F1623E873A8A0DEBFF` |
| Cargo stderr | `9211E4D6F23D05BD2DED8CFD2B4FCDDFA2E43AC59A9FB37A7DAB23A84FC9E37C` |
| Cargo Job | `0D514CE183280DDC7670706F4CF0D253F46FF077349D71585EEEF218FFE56C50` |
| Change stdout | `90F5126D47888955908890537D905A1CF96921238CA49AB551EBA4E278BB2C17` |
| Change Job | `504041CCA12A442796F7FC3713310173BC04AFF1DB14D24E1421BA29754B8E5A` |
| Canonical stdout | `C466F6E4107F2C250BC78619C88F105C2388FCF03CC4777C44A822912F97316F` |
| Canonical Job | `32BF0FCA88ACD2B79B1B360CC76AD65440A01532C837943FB3CD9B6891CA72D8` |

Both specification checks had empty stderr. The PE is the Rust test
harness, not a Wang program, CLI or AOT result. This does not close general
nullability, other backends or other platforms.
