# Verification

Windows x64 on detached b1b932a before integration.

- Offline workspace checks. Four bounded evaluation and seven existing effect
  contract tests pass. Cross-module division refusal matches the same actual VM
  cause, source module and byte span.
- The Cranelift IR unit confirms one eligible call is eliminated and unmarked,
  trapping and effectful cases keep a real call.
- New pure-call and existing typed-operator fixtures pass all five tests in
  strict VM and self-linked Windows native, no failures or unsupported cases.
- Separately emitted a self-linked PE for a refused pure division: both VM
  and PE printed byte-identical stdout, exited 1 and retained “division by zero”.
  Native diagnostic preserves its existing reporting and does not add source spans.
- Native runtime rebuilt; 177 OpenSpec items passed strict validation.
