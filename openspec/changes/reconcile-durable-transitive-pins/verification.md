# Verified Windows scope: durable transitive Git pins

Foshan, Windows x64 MSVC. Source baseline `9a84ab1fa313af3f9e601c6eaec43b835b625530`.
The two integration cases passed at **separate** checkpoints. The first
attempt was not a successful two-case run.

## What the module gate covers

Five Windows foundation checks: **identity** (same namespace/version, module path and declaration, distinct origins and locked commits); **visibility** (public `direct.local_only`, private `outer.local_only` in one graph); **transitive resolution and admission** (the bridge's own `shared` edge, lock agreement and the precise west-only Math diagnostic under the application policy); **offline restoration** ([cached Git commits](../honor-transitive-package-pins/verification.md) and [relocated local ABI 2 bytes](../verify-local-archive-bytes/validation.md)); **retention** ([checked owners in COFF and PE](../prune-by-checked-package/validation.md), not a guess from display names).

- The existing Git restoration case restored A from a peer's B checkout,
  returned `22`, refused incompatible updates and then returned `44` after
  the independently selected commits agreed. This is a checkout/lock test,
  not an assertion that a network service is trustworthy.
- The existing local verifier compared 658-byte ordinary archives after
  relocation, detected a change in only the second same-name library, and
  matched again after restoring it. It explicitly refused nonlocal inputs.
  This is not Git support in `verify-lib`.
- The existing native gate inspected and executed the products. Excluding
  `pkg:Tone` and `pkg:tone` left opposite private marker pairs and kept the
  common dependency in both. The second alias of a pruned owner and a denied
  transitive import failed. The unpruned PE, source and source-free VM archive
  agreed. Legacy bare stems remain a separate selector, not ownership proof.

These earlier results were not rerun. Nothing here establishes per-package
capability grants, arbitrary orphan removal, concurrent writers, transactional
Git cache rollback, package signing, or other platforms.

## Source and execution

Both checkpoints used the [same focused target](../../../crates/wang-cli/tests/identity_application_lock.rs)
with no optional Wang switches, dev/test debug information disabled and an
isolated Cargo target. Git came first on the test PATH. The fixture supplied
fresh private environment blocks, including its own home and Git config,
`GIT_ALLOW_PROTOCOL=none` and disabled lazy fetch. Git repositories and
working inputs were disposable. No archive payload was executed.

~~~powershell
# Initial invocation, two cases. Preserve the first success and second failure.
cargo test --locked --offline -j 2 -p wang-cli --test identity_application_lock --message-format=json-render-diagnostics -- --nocapture --test-threads=1
# After the test-only correction, only the second case.
cargo test --locked --offline -j 2 -p wang-cli --test identity_application_lock --message-format=json-render-diagnostics -- two_origins_one_key_agree_across_source_and_provenance --exact --nocapture --test-threads=1
openspec validate reconcile-durable-transitive-pins --strict
openspec validate package-registry-git --type spec --strict
~~~

### Initial checkpoint

`8c08daf564b23da10fcd7fb10bebd5e96592f777`, tree
`3072062fdb1f2975450c2acb4f15e3fcd856ab5a`.

- `selected_pin_errors_precede_access_to_uninstalled_leaf` passed. The
  declaring lock was required and its reference had to match. A conflicting,
  malformed or duplicate application pin failed before lookup of the absent
  leaf. Matching pins reached the expected cache-miss diagnostic. No missing
  checkout appeared; lock bytes and absence were preserved.
- In the second case the image-oriented test harness saw
  `native image exited with live descendants` at the ordinary run's root
  exit. That case failed before its output assertion. No inner PID, exit code
  or stdout was logged for this call; **no output claim** is made and the
  member was not identified. The outer Cargo Job exited 101 after 1 pass and
  1 failure. Its two streams closed, active count reached zero and it needed
  no forced stop. The original streams and binaries were retained.

### Corrected checkpoint

`c46142f3e8c03c1b78446f446779df2a0c4bf917`, tree
`92422a844c73696574d985cf4ef4089c3aa6309d`. The four production resolver
files did not change. Only the second case selected a `cfg(test)` nested-Git
drain, capped at two seconds within the original 25-second deadline, before
the existing descendant check. The production image rule did not change.
Healthy source coverage uses `check`, not execution.

- Exact second case: 1 passed, 1 filtered, 42.04 s. `check app --json`
  reported four modules and six functions. The application's `shared`
  selected east; the bridge's `shared` selected west. Both leaves declared
  `test.same` / `1.0.0` / `lib.wang` / `amount`. The package and symbol IDs
  differed. The source result and source-backed archive result agreed,
  including the generated archive digest (3,053 bytes).
- Removing only the optional application row did not change the source
  symbol response. Another key, another origin and a spelling differing by
  the final `.git` did not supply that row. Conflicting exact pins made
  ordinary checking, provenance publication and source verification refuse;
  the prior archive and both locks remained byte-identical.
- After restoring the locks, the same graph under `no_math` gave exactly
  one `E_MODULE_DENIED`, at `Math.Iabs` in west's actual `lib.wang` (UTF-8
  bytes `[57,66)`). Under the same profile, the east-only import checked
  with two modules and three functions. With both imports restored, changing
  only the receiver from direct to outer reported the private function.
  All three Git HEADs were unchanged and each worktree was clean.
- Both scoped strict checks passed on their first invocation. Each outer
  process was enrolled before execution. Cargo and both validators exited
  zero with both EOFs and active count zero, without forced cleanup. The
  second case logged 32 inner Jobs (21 local Git and 11 Wang commands);
  27 exited zero and 5 gave the expected refusal status 1. Eight initial
  active counts were 1. All 32 reached zero with both streams closed, no
  issues and a maximum observed drain of 33 ms. No member names are inferred.
- A post-test PowerShell collector confused two names differing only by
  case and refused to pin the path. Separate checks against the original
  Cargo JSON, source paths, actual AMD64 images, depfiles and hashes
  established the artifacts without a second execution or build. The two
  CLI hashes are recorded separately; binary equality is not claimed.

### Measured identities

~~~text
west   8995ae71cb0d27e1ecad53af9fc8d35271ac958e
east   72876c09e9b70c7566c241429c495e4a9f780e75
bridge 98becd1cbc7142714edbbb4babb9f5338e46d810
~~~

These are the synthetic commits in this run. Fresh local commits need not
have these same hashes. SHA-256:

~~~text
initial CLI       C270DDD5BD67DDD7A1E8ECD2EF391F70874C10297265CFA80E999210251CFF8F
initial test      70579FBCB84266B893A31824025094FDCAF4CCEF9B69A67B847CB547DE6F7A68
initial stdout    1756F04388DE913425D3AAE6F8021DC4CF4EB792DFBBE302FC6F83F9BA52130C
initial stderr    4109D91C27CD0447A7F68351ED9F794BF5F85746BC95C7CBEBCD3DC0B63C4410
corrected CLI     5055D876E5AC4E0DF041C5273D81D6C00EDD9A512BF66E1AF5EBC90B5D99D2BC
corrected test    983BED001B230F5D9D3DA2BA4B60B1B03770CC62AF41814D866E623898A8AD7B
corrected stdout  721A94B0EA8A1D4FD69129FF301B7AEC4D1AEBCF63DC23B973260CFC1761C6D3
corrected stderr  5E7C71562E724704876819490D14C4E6B041786B2972D1CA5112024C45068FC2
CLI depfile       6F1995F35215DA6DB13420590412835907B5FABD3F044B818ADC2A6EEE8DAFDA
test depfile      CA015C5ACC6299C268E7D4D4B9E48E9E27C1DDA95BE9626676692BBD7F05CDD9
stable symbols    8FD567C489591BA43454FA1DA8CC43EC3E3E585B1D00F97E4671AB06471C8C4C
archive           A45B04E93187B76023D40526C167E63F1328AD95030B3DD19EAD0D5807FC36CB
~~~
