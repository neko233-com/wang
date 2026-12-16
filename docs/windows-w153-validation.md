# W153: Map misses, ordinary Join forwarding, and typed DLL names

The Foshan batch checked three product directions, separately from the
experimental process-custody work:

- The ordinary VM carries borrowed checked caller roots through successive
  exact immutable Task forwarding calls. A reached Join checks the same
  bounded graph including the oldest live arguments. The raw-view,
  copied-byte, and pure same-stack controls passed. This is not a general
  proof for unspecialized dynamic calls or parked or native coroutines.
- Typed DLL declarations reject empty or interior-NUL names before a VM
  or native binder can act. The emitted VM diagnostic and native validator
  retain their public message forms. Existing ordinary names, bare host
  extern declarations and decoded UTF-8 spelling are retained. This does
  not claim that Windows native and VM DLL loaders handle Unicode identically.
- Checked Map `Get` and `Remove` distinguish absent keys from stored zero or
  false. The native path checks membership after evaluating receiver and key
  once; the VM test also checks that a failed Remove preserves the original
  map. Existing scoped byte-content keys remain tested; no new Map-wide
  structural-equality claim is made.

The initial local default compile took 37.909 s. Four
actual pure roots shared 39.372 ms of process lifetime. Join and typed DLL
declarations passed. The original Map fixture used a reserved identifier,
and the initial VM binder test expected the direct native message rather
than the outward VM diagnostic. Both genuine failures were kept. Only
those two fixtures were amended; the narrowed offline rebuild took
35.122 s. The two corrected cases then passed in a new common-start wave
with 34.984 ms of actual overlap. The two earlier passes were not replayed.

The corrected ordinary AOT link-only test produced three separate Win64
images using the same embedded runtime objects. A bounded native wave
then ran them in independent, source-free directories with one active
process permitted per Windows Job. Actual three-way overlap was
24.818 ms; management from wave intake to receipt took 292 ms. All exited
with both streams closed, zero active processes, and no forced cleanup.

| Direct native case | PID | Expected result verified |
| --- | ---: | --- |
| Present key and stored zero/false | 3400 | Exit 0, one receiver, one key, exact success output. |
| Missing Get | 109924 | Exit 1 and byte-exact diagnostic with UTF-8 é followed by a literal NUL; no later operand. |
| Missing Remove | 94148 | Exit 1 and exact unsigned-max key, no later operand. |

The separately isolated experimental custody witness returned its expected
original process exit (37), dual EOF and natural empty Job with a
kernel-enforced one-active-process limit. Its stricter overall receipt
refused unresolved cumulative accounting. It was not repeated and is not
included in this release.

Evidence SHA-256: initial compile
`508141F4114DD6CECBEBAA74B7DB48158060926753B23E847F422770262FCF6C`;
initial pure matrix `EF92A18AF5C031F6BC3F1E8245408CA74CDAEAE6B293316CB55BFF5EA6FDB404`;
amended compile `67D81082D867AF72E4C6BBDE7A86E81EDE9D4CD797B4F588BF8D221E8B8EA4F2`;
amended pure wave `FEB30D5CA436E2EEE1BDFF1D9FAC4F5D3ECEBCC935A86EF533FB0C3C92FD75F3`;
Map LinkOnly `B7AAD9BDE2FA85ACC616D5FAA84497D8B36C0CEE415F0402D1F36E3A68A6791B`;
native Map `F8896C817D71700CA7136185662EDA24F469A77C9F810837A4AFD2675336421D`;
strict Join scope `B97DE36B7DF57A6D9F8E915C8E6EEBB6FDEC9A68371CEC5214EC25878439CCC5`.

This is targeted Windows verification, not a formal Windows sign-off,
an installer acceptance, or results for any other platform.
