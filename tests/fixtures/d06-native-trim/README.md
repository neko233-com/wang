# Ordinary Win64 GUI module trimming witness

Use the authorized exact Windows x64 MSVC candidate compiler and the existing
`native_module_trim` integration test. It uses only four bounded GUI products
from one manifest and profile in separate owned temporary outputs. No window
is created. Build and launch each tiny product through the contained Windows
Job runner, not from Explorer. The command used for every build is
`wang build-bin . --backend native --mode app --no-plugins --profile tiny -o NAME`.
No lifecycle hooks, external dependencies, renderer, plugins, crypto, VM
bundle, optional runtime replacement or other OS is involved.

| Product | Checked entry | Difference | Exact logical stdout |
|---|---|---|---|
| `empty` | `empty.wang` bytes as `main.wang` | None | Empty |
| `single` | `terrain.wang` bytes as `main.wang` | Single terrain program module | `27\n` |
| `full` | `import "optional.wang" as optional;\n` then exact `terrain.wang` bytes | Adds the optional module, its one initializer/marker and clock domain | `d06: optional clock initialized 7aa2\n27\n` |
| `trimmed` | Identical bytes to `full` | `--prune=optional` only | `27\n` |

Require rc0, empty stderr, and retirement with both streams at EOF. Only the
full product contains the optional marker in both artifacts, the live clock
entry reference in the user COFF, the `os` PE runtime domain and the actual
clock API import. Inspect real AMD64 GUI PE imports, real COFF/object and image
sizes and code-section lengths, then match module decisions, direct imports,
image library list and sizes with `wang.pack.json`. Record kept/omitted
runtime input bytes separately from final artifact bytes; PE alignment can
hide a change in file length. No debug symbol count is required.

For the fail-closed control, substitute the exact `required-json.wang`
bytes and add `--prune=JsOn` targeting `trimmed`. A native diagnostic must
identify the retained implicit initializer and leave all three prior files'
identities, sizes and hashes unchanged. The report classifier case uses a
synthetic set of exact retained entry names; these fixtures do not qualify a
separate physical Sync runtime asset. The test caps each artifact read at
2 MiB and cleans its exact file list without recursive deletion.

This is not full D06 acceptance. It does not bind a compiled module/profile
selection to resource-pack group receipts, verify release-size performance,
prove platform-wide trimming or enable `--prune` for staged publication.
