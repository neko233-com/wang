## Source and directed checks

Run `pwsh -NoProfile -File ./openspec/changes/check-serial-unit-selection/verify-source.ps1`. The only source substitutions are the explicit Unit projections and the single direct start in each program. Use `cargo test --offline --locked -j 2 -p wang-core --lib --test checked_unit_await -- unit_select_graph` for the isolated checker group with `WANG_P01_TYPED_ASYNC=1`. Check refusal separately with the variable unset.

- Retained: 8 sites; selectors 0,1,2,0,1,2,0,0; targets 0x70924; edges 0x0080404030080806. Conditions at ordinals 4 and 9. New bits 7, 56 and 64 at PCs 1, 4 and 7; outgoing masks 7,7,7,63,63,63,127,127. Owners at indices 1 and 4.
- Four tasks: 7 sites; selectors 0,1,2,0,1,2,3; targets 0xf3924; edges 0x0000404030080806. Conditions at 2 and 5. Only PCs 1 and 4 add bits 1 and 2. Neither graph writes back.

## Execution

For source VM, source-absent cold and self-linked PE, require the retained control's stdout lines in order: 10/11/20/22/82; 10/12/20/21/128; 10/11/20; `multi-branch graph clean`. Require exactly the original second predicate fault on stderr. Check all three owner-baseline assertions.

Never start the gated program without a controller. Use separate working directories. Create `graph-right-first` before launch only for the right-first order. Read `graph baseline` and release first. Read the first committed choice and release chosen. Read the first selected completion then the second committed choice before releasing other. Read the opposite completion before releasing final. The four files are `graph-release-first`, `graph-release-chosen`, `graph-release-other` and `graph-release-final`. Expect a single final `graph converged` and empty stderr. Compare the process thread inventory at all four epochs, requiring one fewer PE gate thread at each release and no new thread. Bound and reap only the launched process tree on every path.
