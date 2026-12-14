## Source and directed checks

Run `pwsh -NoProfile -File ./openspec/changes/check-serial-unit-selection/verify-source.ps1`. The only source substitutions are the explicit Unit projections and the single direct start in each program. Use `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_select_graph` for the isolated checker group with `WANG_P01_TYPED_ASYNC=1`. Check refusal separately with the variable unset.

- Retained: 8 sites; selectors 0,1,2,0,1,2,0,0; targets 0x70924; edges 0x0080404030080806. Conditions at ordinals 4 and 9. New bits 7, 56 and 64 at PCs 1, 4 and 7; outgoing masks 7,7,7,63,63,63,127,127. Owners at indices 1 and 4.
- Four tasks: 7 sites; selectors 0,1,2,0,1,2,3; targets 0xf3924; edges 0x0000404030080806. Conditions at 2 and 5. Only PCs 1 and 4 add bits 1 and 2. Neither graph writes back.

## Execution

For source VM, source-absent cold and self-linked PE, require the retained control's stdout lines in order: 10/11/20/22/82; 10/12/20/21/128; 10/11/20; `multi-branch graph clean`. Require exactly the original second predicate fault on stderr. Check all three owner-baseline assertions.

Never start the gated program without a controller. Use separate working directories. Create `graph-right-first` before launch only for the right-first order. Read `graph baseline` and release first. Read the first committed choice and release chosen. Read the first selected completion then the second committed choice before releasing other. Read the opposite completion before releasing final. The four files are `graph-release-first`, `graph-release-chosen`, `graph-release-other` and `graph-release-final`. Expect a single final `graph converged` and empty stderr. Compare the process thread inventory at all four epochs, requiring one fewer PE gate thread at each release and no new thread. Bound and reap only the launched process tree on every path.

## Combined Windows x64 receipt

Exact tested source 7a687375e43aa4e1cbbf6fa1d02b50b8d533d18e on the sealed C4/D2 aggregate. Matching local runtime COFF 8658C4A30BA0EFCA7F33AE2A308DB03E051A274237FBFCDEC348FA0D849E8F6D, typed CLI D9BB4A3D68F37A7A20361BD3EA05033314A669B216A64CF5C1007714AB0277BE. Five front checks, one directed VM group with eleven graph scenarios and one native lowering test passed. A separate bounded MSVC C probe had 13 schedules and 12 refused enrollments. Both derived original fixtures completed on actual VM, cold no loose source and self-linked Win64. Exact original decision order and single second-predicate diagnostic held, retained owner controls passed; both gated choice orders reached Win64 thread counts 5 -> 4 -> 3 -> 2 without starting a new worker, and VM/cold pools stayed constant. Cold SHA-256 graph 2FB134B2CE6185563B3754C18FDB4D63CCA7C214CE6195D2E0940C1410CCBEE9, graph_workers 8EC0C0757139AA9C5CBC122D7EAE8A3F1D798D933CE3D640D43E8970618E9CE9. Older enabled C4/D2 ABI3 refused at reproof before installation, and public W20 disabled ABI2 refused the header. No owned process remained. This does not claim an exact same-source flag-off rebuild, nested forms, broader graph acceptance, public activation or later platform approval.
