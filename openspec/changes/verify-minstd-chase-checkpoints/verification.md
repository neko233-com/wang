# Windows x64: complete MINSTD chase replay

Measured [fixture](../../../tests/fixtures/minstd-chase-replay.wang) at `8a8dc8a25f6dce7ee256c59c275dc8b94a8c48bf`, tree `8d571a65f069ecd8d19e9d85176976667e5e5e2a`. The nine files added or changed relative to `e58ed177748dc04bd1baeba47355d0a6fe0b25d2` were the fixture, documentation and specification only. The frozen default CLI was built at that parent, not rebuilt for the fixture. Its producer manifest, depfile, four embedded Windows object ranges, six-source Types marker and the exact 2,315 embedded bytes of `minstd` were checked before use.

## Results

Each route ran once. The [independent reference](validation.md) calculated each RNG word by modular exponentiation from seed 233 and the two positions separately using a repeating 3, 1, 2 tick sequence. No Wang output was used to construct expectations. The checker compared all complete LF records and the full byte arrays, not only the final hashes.

| Route | Complete records | Bytes | First difference |
| --- | ---: | ---: | --- |
| Source VM | 10,000 | 237,123 | None |
| Cold ABI 2 archive VM | 10,000 | 237,123 | None |
| Direct self-linked AMD64 PE | 10,000 | 237,123 | None |

The terminal row `10000:687772300:14077286` decodes to RNG state 687772300, leader 3436 and follower 3430. One private clone of the independent transcript changed only row 5000, from `5000:1677171917:278581` to `5000:1677171917:278582`. The first-difference check returned **5000**. Neither the fixture nor any actual capture was changed. This is a host-side control, not a second execution or a new public comparator.

The archive contained exactly `main.wang` and `deps/pkg0/minstd.wang`, both byte-matched to source, and just the entry's import of minstd. Cold execution used a separate home and only the archive in the cold directory after moving the loose entry copy out of scope. Its only stderr was the two-module installation notice. Source and PE stderr were empty. The default pack manifest identified a self-linked PE and the image was AMD64 PE32+.

## SHA-256 receipts

| Measurement | SHA-256 |
| --- | --- |
| Fixture | `AE5B56BA3AB9FEC824E9F411E8867D9BC4A4238FDBFA1D9D1732E72813172438` |
| Unchanged minstd package | `A7C1B97CC4784179912997109C3AEA75429E5A210D67186B03B2AE11B130D026` |
| CLI | `497951043846471DBD64155191798AB6B72027169FBEC926D9AEBCCF0D428A72` |
| Depfile | `5A6BA117FDC97CA23154EAE98BCE672DECEDB4C51153B87CE810291D2CBCEEB1` |
| Build manifest | `A7FCB348978280CD35F5C3E86DE1D9034879E69517F68F90D310C8873F515151` |
| Original validation plan | `75F72666BE43B2CDBB54890706545971A994835BA384316928E5D807F96F5D0B` |
| ABI 2 archive, 4,313 bytes | `84253C8C377AA20397C382D9518EDFA6B62C38A0F4753DB346BFBA04D775FD7A` |
| PE, 11,264 bytes | `A5851598DBC406077EF658129B1E1D0425B88E8B81562D4C9289C1205F3D3A6C` |
| Native packaging manifest | `336FB9636F7D7C408C5DF4617DE8257D4A2D15FA6820863FCC0695B96D295FCA` |
| Each transcript and oracle | `475BAE9D35843FB2B4D93D70BF633D429BA0C2DF8695808AE577502C4B4594E6` |
| Final row including LF | `DAEF15C15895E24DC55E156C0DB1E06B507DA090ADE71CE06DA09B822E6B2F97` |
| Private comparison control receipt | `D9BD4EB2D360815E4F1A412EF3E6D8D2BB9D954BD65CF52B9EBD9971B5059CCE` |
| Gate script | `556CFF3C4844D52F25E96B85C217ABCDA36CCFB2E97085FE8E86CA83C6C33079` |
| Local 69-entry receipt index | `AE503C0E0DEC67D0FAA542A73F590BA4CF108B7E3A10A66102F6C9C74B0117E3` |

The format check reported one checked and none changed. The change and `stdlib-minstd` both passed strict OpenSpec validation. The three consumers, archive writer, linker, format check and two strict checks ran in eight bounded private Windows Jobs enrolled before execution. All exited 0, both streams reached EOF, and each Job already had zero active processes at the first exit observation. No forced stops or reruns.

Only the integer tick and transition helpers were annotated for purity and determinism. The recorder allocates a list and the observer prints after the loop. This verifies the stated fixed-input scene, not a global strict mode, scheduler determinism, arbitrary I/O isolation, floating-point replay, allocation bounds or other targets.
