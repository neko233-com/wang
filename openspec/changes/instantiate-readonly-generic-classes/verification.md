# Verification

Windows x64 detached from 71ecfc4. Before the change, the inferred
`Holder<T>` int32 getter was accepted as bool and the VM printed 2718.
A direct float64 getter printed 1.25 in VM but native compilation
refused its erased type. The int32-to-bool case now fails in ordinary
checking: `type mismatch: expected bool, found int32`.

- Four focused `wang-core --test generic_classes` tests pass, including
  module identity, repeated construction, malformed declarations, exact
  flow, 64-instance budget, and fail-closed boundary cases.
- The migrated `language` test and two reflected constructor regression
  tests pass. Source and stable symbol filters omit concrete class clones.
- `wang-aot --lib generic_class_getters_use_private_concrete_receiver_signatures`
  passed. The three local x64 COFF functions use the ordinary I64 receiver
  with F64, I8, or I64 string return; no erased getter is declared.
- With the embedded runtime assets regenerated, the strict VM and native
  runs of `tests/b04-inferred-generic-classes.test.wang` both pass 1/1,
  zero unsupported, and print `1.25`, `false`, `neko`. The migrated intro
  `examples/generics.wang` runs with the same stdout on VM and standalone
  PE, including `holder = 9` without a contextual result binding.
- Changed Wang sources format cleanly. Capability and active/scoped
  OpenSpec match the partial scope. No full or cross gate ran here.
