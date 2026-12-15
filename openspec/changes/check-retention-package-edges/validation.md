## Planned finite Windows gate

Use the next approved default shared CLI. Stage only
`tools/retention/package-edges.wang` and its actual
`tools/retention/src/explain.wang` dependency. Invoke the authored fixture
once as source VM, then once from a source-absent ABI 2 archive, and once as
a new self-linked AMD64 PE from an empty working directory. Require real
bounded jobs, exact exit/streams, and default unchanged module policy. ABI 2
contains exactly the entry and source-file dependency, no package links
and no required package capability. Direct JSON/Set/Map/List/Io calls keep
the existing policy checks. No filesystem or network call is used by this
fixture.

As a separate optional consumer of genuine evidence, the already sealed
W77 YAML order-ledger fixture produced `wang.pack.json`
SHA-256 `F1E0BCCB3A6B70DAFCCE64E9E25830DA93D2ADDFE8FA15983EFCAD7B8B38D006`.
The actual retention tool can read just an unchanged authorized local copy
with `--why m4 --imports`: report module 4 is decimal and has direct
bigint module 2, while the source import path goes from main through report
to decimal (0 → 1 → 4). This optional job does not rebuild the input or
assert that an old PE still matches the manifest.

The fixture expects the original included/excluded order, two identical
package tuples, one valid direct file import without a package tuple and a
legacy function-only report. Finitary refusal controls exercise wrong
arity, empty names, a string ID, indirect/unknown targets and existing
missing import precedence. These are normal `Explanation.ok=false` values.
Independent expected output: 21 LF lines, 727 ASCII bytes, SHA-256
`638D871786DE2F317BB1CFB30327460B9C08C799B5EB858BF4005617E3106F24`.

```text
sample modules 3/4
m0 main.wang included
m0 imports: [1,2], packages: [["atlas",1],["atlas",1]]
m1 palette.wang excluded
m1 imports: [], packages: []
m2 helper.wang included
m2 imports: [3], packages: []
m3 other.wang included
m3 imports: [], packages: []
module path: m0 -> m1
bytes: object 42, linked 100, appended 0, total 100
observed import libraries: ["kernel32.dll"]
arity: invalid package edge: m0
name: invalid package edge: m0
type: invalid package edge: m0
indirect: package target is not a direct import: m0
unknown: package target is not a direct import: m0
first: unknown module import
legacy functions 1/1
m0::main (object: defined; image symbol: not visible)
bytes: object 42, linked 100, appended 0, total 100
```

Only source and static oracle are prepared; no program, toolchain or strict
validation has been run.
