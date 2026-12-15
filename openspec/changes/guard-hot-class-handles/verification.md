# Windows direct class handle receipt

Measured source `3cdf0b00e71071c1f004824d418d594a407fa2dc`, tree
`d17071f09f28fa2ab822b99668f3c5847d0e2107`, parent
`531df9d10bd3ed8063e6d4cf6b54cd35830780c5`. Windows x64, fresh private
target, Cargo locked and offline, test/dev debug 0, Wang overrides unset.

## Scope and compatibility

This is a **breaking restriction** on direct Rc/Weak class preservation.
An equal graph-local key is no longer enough, even if the declaration did
not change. Use a cold load or initialize fresh slots for mutable or nested
class fields, unproved identity, a moved key, an independently held inner
object, or a live observer without its matching direct retained Rc root.
The retained class must be concrete and nongeneric, with unchanged readonly
bool, integer or string slots. This does not change bare-object migration,
convert old fields, rekey objects or give weak observers a new API.

## One focused run

`cargo test --locked --offline -j 2 -p wang-core --lib hot_schema::class_handle::tests:: --message-format=json-render-diagnostics -- --test-threads=1`

5 passed, 0 failed, 0 ignored, 123 filtered out. Three unrelated unused-code
warnings in reflection.rs were retained in stderr.

- `hot_schema::class_handle::tests::same_owner_preserves_the_object_clones_and_weak_observers_in_either_order`:
  the same candidate kept the model key, swapped two other imports and
  declared its weak observer before both strong slots. A fresh VM printed
  `99\n99\n0\n0\n`; after one compatible reload the VM printed
  `7\n7\n2\n0\n`. Both runs returned 0. Weak witnesses confirmed the
  original Rc allocation, the original inner object, the two outer clones
  and the original live and expired observers. Strong counts were 2 for
  the outer owner, 1 for the inner object and 0 for the expired observer.
- `hot_schema::class_handle::tests::neither_a_moved_class_nor_a_reused_key_authorizes_the_old_object`:
  declaration checks distinguished key movement from a different owner
  reusing the key.
- `hot_schema::class_handle::tests::layout_field_permissions_and_unproved_graphs_require_cold_load`:
  field order, integer width and mutability changes failed comparison;
  unchanged mutable, array and nested class layouts were also unproved.
- `hot_schema::class_handle::tests::stable_field_ids_cannot_change_slots_even_if_the_types_match`:
  an identity mapping passed, but a schema version increase with exchanged
  IDs did not permit retaining the original slots.
- `hot_schema::class_handle::tests::retained_root_index_is_non_owning_and_rejects_inner_aliases`:
  the isolated ownership guard distinguished the matching root from an
  unrelated allocation, rejected an extra inner alias or busy borrow, and
  did not keep a dropped owner alive.

Only the first case used VMs. Negative controls were standalone schema
or ownership predicates; no incompatible graph was run. This does not
demonstrate general rollback, arbitrary object graphs, watchers, archive
migration, native Wang code or other platforms.

## Specification checks and process ownership

- `openspec validate guard-hot-class-handles --strict`: valid.
- `openspec validate hot-reload-modules --type spec --strict`: valid.

Each process entered its own Windows Job before execution. Cargo (PID
90828, 300 s limit), the change check (100064, 20 s) and canonical spec
check (52916, 20 s) exited 0. Each had both streams at EOF, zero active
members at root exit and final observation, and no forced stop. The
two pinned local Node OpenSpec checks had empty stderr.

## SHA-256

The PE is the Rust unit test harness. Its depfile includes interp.rs,
hot_schema/handle.rs, hot_schema/class_handle.rs and the focused tests.

| Evidence | Digest |
| --- | --- |
| Inputs index | `398A368981C1201793017462A6B672F0770525FAAF63E329A35D6B108E374254` |
| Compiler artifact JSON | `4ECF97C1885AC26E8AF525759C7983C692FBA49649A93B9D6EDA81D5C765509D` |
| Artifact and cases index | `52D03BA924522956F16CAB823FBD0B39B66E20B5D42A84F2F3437F016E281C13` |
| Rust unit test PE | `63E7CE6EB60A82C2FADFAE9DA11E0594456CFAB03CFCA4BB352A36FBD8A3F61E` |
| Rust unit test depfile | `B4934DE4F2EDDA5F8A093964D8C6D34011DEACC3F0C15D1F183A2460CBE105D4` |
| Cargo stdout | `0270541FE6058B7ED914E07E817C5172FC2049AD69FA42399BC40E5044CA78BE` |
| Cargo stderr | `5E1A05CDC6D04D2002867BD2152F476899E1AC9BE25A73B1C67141FF12127788` |
| Cargo Job | `FA4E5A96E3E1D2D428B1B83DC786C9373B26F1BFA9CC390FB132E81703A2FF82` |
| Change stdout | `3A19929BB7BE92AF7C90EB2D0D12A5B21A89DE423EF54F1EA63620DE21F969E0` |
| Change Job | `057DD66F5B34EA79B1087E3261BFAA1ADEC75ECD4D27C280E31ECFE543201770` |
| Canonical stdout | `F7C598D19B44C5BC6BCE742D7C0323B3379C10BC10B78E4F9E37041B7DA1B8AB` |
| Canonical Job | `0070FC6BE2C258D5F25C683B648AAE317D9D3DA9CB984ADB9B752B17A2F1A0BB` |
