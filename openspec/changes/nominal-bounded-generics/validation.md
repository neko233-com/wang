## Local focused verification (not yet run)
- wang-core integration test nominal_bounded_generics: verify distinct
  same-display-name class instances, bound method identities and original vs
  rechecked rows, source VM and independently reopened ordinary ABI 2, and
  rejection of unsupported/deceptive inputs including an unused bad body.
- wang-aot unit test concrete_nominal_bound_uses_private_class_handle_signatures:
  exact private Win64 class-handle/typed-scalar ABI and actual COFF definitions;
  the symbolic template is never emitted.
- The Windows test stock_windows_preflights_admit_ordinary_bounds_and_refuse_a_typed_mix
  exercises the actual stock source, no-plugin native source and archive pack
  preflights without executing a worker; legacy syntax retains its executor.
- Use the same three <1 KiB .wang fixture files in a stage-owned directory with
  supervised stock source run, stock build-lib and independent ordinary ABI 2
  reopen, plus stock build-bin --no-plugins. Require the resulting standalone Windows x64 PE to
  exit zero with stdout 26, 25, 12 (separate lines) and empty stderr; no active
  process/handle debt. No GitHub Actions, large fixture or full regression.
