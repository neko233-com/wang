# Verification

NEKO233, Windows x64, existing MSVC Rust and the self-linked PE path; no C++
exporter or VM fallback.

- Six explicit-take Rust tests exercise ordinary check failures for double
  use, left-to-right arguments, short circuit, match, loops, branch joins,
  aliases, unproved sources and unsupported declaration/dispatch paths.
  The VM live-object probe observes the transferred object while the
  callee owns it and observes its release before the caller scope exits.
- Thirteen existing ownership and escape tests and one Cranelift object
  declaration test pass. The latter retains ordinary linkage exports but
  confirms the taking function is local, even when public in Wang source.
- Nine CLI query tests pass. The symbol test checks Wang-symbols/1 and
  zero-based indices only on marked function rows.
- The two Wang positive cases pass each strict backend with no unsupported
  cases. Separate VM and standalone bin-aot PE executions produce identical
  output for both single-module and imported direct call positives. The
  imported caller's alias fails E_TAKE_OWNER. Ordinary check, run and
  build-bin reject reading the earlier operand with E_MOVE_USE.
- OpenSpec strict full validation passes. Independent editor submodules
  and remote CI were not exercised. This does not establish deep ownership,
  default borrow/escape coverage, native class destruction, or arena safety.
