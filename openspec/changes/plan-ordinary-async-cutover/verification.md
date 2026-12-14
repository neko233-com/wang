# Foshan · source audit only

Base `0c714601a2c088565fb3f96ca48c3800a1ca9d8c`. In PowerShell 7 with ripgrep available:

```powershell
pwsh -NoProfile -File ./openspec/changes/plan-ordinary-async-cutover/audit.ps1
openspec validate plan-ordinary-async-cutover --strict
```

The audit matched 29 continuation files, 42 async workers, 57 source launch sites and 109 source waits; two synchronous sources contain six declarations and eight prefixes. It compares per-file caller/worker edges with the ledger and checks 45 bindings, four direct channel sends, eight discarded handles, 40 starts in main and two inside resumed parents. It also distinguishes 92 instance Join, seven instance Await and ten static Join sites (two match selectors).

The five files in [the earlier migration](../migrate-synchronous-wang-callers/design.md) account for seven declarations and six prefixes at `bc1e09e`. The remaining example has **three** actual prefixes, not four. Rechecking the seven original files at that revision gives 13 declarations and **14** prefixes. The stdlib io/server prose and the example's comments and output marker are not operators.

This is a text audit of the current fixture shapes. New interpolation, multiline launch syntax or a changed corpus requires reviewing the source again. It deliberately does not execute the fixtures, check Rust-embedded code, infer runtime invocation counts, or certify a release. Do not wire it into a permanent gate that would require the retired launcher.
