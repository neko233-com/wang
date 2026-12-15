# Windows x64 checked task root: measured opt-in, not published

The tested source was `ecc758a5951ba7b18c9dd56889baa9217370e510`, tree
`3a64fc3e81dab81d1575a0d8874eb85c5b31d92c`. The distinct test checkout
contained only the independently approved six-line manifest and five object
copies in addition to that source. This docs-only child contains none of those
inputs, objects or executables. No release, default, cache or ordinary asset
was changed.

## Object producer and trust boundary

- Fresh AMD64 ENTRY (299,548 bytes, 1,179 sections, 4,490 relocations):
  `7E402872092626EC7ABAE52EEC33679A6D95B7330CC3C7D4042C1282F5D88AA2`.
  The 18 raw inputs and exact production selector were framed into
  `wang_fs_root_input_v1_a1721b29a9de3cf9a168ed7ed68afcc73353cf3e82a896463685280d193d45b5`.
  Static inspection found the one matching marker, startup, seven strong
  checked hooks and real OS references; generated main and image remained
  undefined at this point. No testing/ledger symbols were found.
- Fresh separate AMD64 stack object (532 bytes):
  `1428A286EE3E39CCBF41DBDE4ACCA51F629541CCEBA8C60C91FAF31F0E732C84`.
  Both stack labels were in one code section; no external definitions were
  needed. The raw stack source was
  `C58A91F3FE8C0FC901DB86482A827E9F3EBE6F3602FF179C6CCE11F7BD05BA60`.
  The three other object hashes carried into the pairing were Types
  `BC3581C61A49BEB5E027EC2A8F64155B7A9C465377DEB40617A86959C1AC972E`,
  Sync `EE2E15FAC0C93ACA4CDB11E7641E038D3EB4D9EAAB0679E8A1F15B52DC9E6942`,
  and Log `E15E539E705B0E5A00CD199F4D7DD7D762AD997E6E46A41E5099B6165E089572`.
- The original producer stopped **before** either compiler process started
  on pre-start receipt serialization; failure SHA-256
  `95D75F38626E8C600E4BE6525FDF4D1DF21DBC7FC4CBC40794ACC6C5BC81859B`.
  A separately reviewed diagnostic-serialization repair retained the failure
  and left the compiler inputs and selectors unchanged. Actual CL PID 100452
  returned 0 in 1,047 ms with both EOFs; the single identified, owned auxiliary
  VCTIP PID 39072 was then reaped. CL Job accounting ended at zero but was
  **not** wholly natural. Actual ML64 PID 130124 returned 0 in 39 ms, with
  both EOFs and natural Job active count zero.
- The independent reviewer approved the measured receipt
  `2D94FA00A56873C6D20E78785EB8EC7DCD88922C744105A14176464BDB6A70AA` for
  this private pairing. The resulting six-line manifest was 432 bytes and
  `CE7187D047292E22762C9FFDA52B7A0BBF7B7B2AD3DED664CF78EA1C09280FC0`.
  This is an independently approved exact private input set, **not** a
  publisher signature or a release manifest.

## Actual CLI and programs

The first launch request was refused by the second capacity check before
starting Cargo or writing a start receipt. After the slot was reauthorized,
the one allowed offline build used
`cargo build --locked --offline -j2 -p wang-cli --bin wang --message-format=json-render-diagnostics`.
The actual compiler artifact and dependency files matched the provisioned
source; the five complete object byte slices were independently located in the
compiler image, and its generated embedded recipe contained the six exact pins.

| Artifact | SHA-256 |
|---|---|
| CLI (34,919,424 bytes) | `15C586B9F4699C0716FCB10E0B6E71C9029CE992EFA1349DD5137FC83BEC4522` |
| CLI dependency file | `97E1B3FB94DB5C3FAE708B84A9A81B794F13429407F1520695CFF572A3345448` |
| AOT dependency file | `C732EF1A1476CA57E4E07A0E40F9DE9D91B514238372A08767C840E99DE1128B` |
| Generated embedded recipe | `BE59A3FC1E4137101B5DC3FFB7352C19F18238ED714C9930624AEBD6D8C09103` |
| Compiled-artifact receipt | `4CF13267893DC62F691EBF569230B16EA72D4C04A021C44575407D6977F2B0D0` |
| Final scope receipt | `E7087599714CEB8B55ED9716C3970E87E2353EA6088E68E7AF908097F10FF28F` |

The actual user-facing invocation was
`wang build-bin <source-project> --no-plugins --checked-task-root -o <fresh-output>`.
The checked fixtures had no build hooks, plugins, dependencies or process
effects beyond their finite checked task/deadline graph and bounded output.
Each emitted object was independently checked for the immutable 80-byte image,
the two correct pointer relocations and the exact roles and calls. Each pack
reported `win64-fs-entry-v1`, no incremental mode or appended bytes, and import
and retention evidence matching the independently parsed AMD64 PE32+ Console
image. The ready worker's error edge and the aborting root's primary-error edge
were distinguished; the latter image did not contain a worker diagnostic edge.
Both cases linked from their exact two-file source project. Neither source
nor private home/cache or work directories gained application files.

| Owned job | Initial PID | Exit | Time to exit |
|---|---:|---:|---:|
| Cargo CLI build | 104972 | 0 | 118,817 ms |
| Ready link | 95064 | 0 | 1,670 ms |
| Ready PE | 66532 | 0 | 1,573 ms |
| Abort link | 72680 | 0 | 176 ms |
| Abort PE | 87244 | 1 | 59 ms |

All five PIDs were admitted before execution as the sole initial Job member.
Both streams reached EOF in each case and all five Jobs reached zero active
processes naturally, with no forced cleanup. Each PE ran exactly once with
no argv in its own empty directory and a 15-second guard.

| Case | New PE SHA-256 | Generated COFF SHA-256 | Pack SHA-256 |
|---|---|---|---|
| Ready | `958075C309F4382AD2A41B45395EE2E43E7C7D449278A54D563B8F3FA1A627C1` | `E746F52C8EB974E3F8AC6C5B46B41C530641154C14AED9D71D031D147115EFEA` | `891D7E9B682FAE7FA0BB7512426304053C3D8F6A71B8C78F50D1221ADCBDCD47` |
| Abort | `8ADEDED5A03410BA1969E2A14338016DA717963A075C5D928E6C53A1553862E4` | `0C9F3931A3BD57986BFFE99A4645F786626786CF114A3E814F35248E7CA9BE45` | `ED25373E29E9886CBE345571B3B9EED02ACC0DEF27B550681C972A444BE4700E` |

- Ready emitted exactly `42\n` (3 bytes), no stderr, exit 0. Run-receipt
  SHA-256: `8D9C85970B93F933468F59E469A50945E45722940B5F4656033FCF53981FC430`.
- Abort emitted exactly `43\n` (3 bytes) and one original
  `wang: root interrupted\n` (23 bytes, stderr SHA-256
  `1905BADE9876BF50B635B68026104D8E8F5DB1541B5DF2C0252B62B936173810`), exit 1.
  The false observer branch was observed; no alternate branch occurred or
  was retried. Run-receipt SHA-256:
  `FFF14FF1BAEE5EE77E36F0CC0F45DB11136659AD3F3AB7D4E7734AC02C20A5C8`.

These are scoped production-code outputs without observation hooks. Process
completion and the observer's false result do not show a parked frame, an
applied explicit cancel or its terminal kind, internal owner counts, or the
worker/service Wait and Close events. The older instrumented run is separate
evidence for its prior image. We did not run the cancel fixture, unsupported
selections, an ordinary-path control, Rust unit tests, the packaged-pair
negative test or OpenSpec strict validation in this gate. Hosted, plugins,
other targets, cached or arbitrary task graphs and default activation were
not tested.

## Later integration, read-only plan

The local main and local remote-tracking ref were both
`620a110821d56048dc0e781e6647cde5c6a6e4f8` at inspection. Relative to
`2286c3e5`, the two intersecting source paths are `wang-aot/src/lib.rs`
(shared scalar CFG and FnState additions) and `wang-cli/src/main.rs` (trusted
preview dispatch). Preserve both additions and the ordinary
`emit_main` / build route; the checked route is an explicit choice and must
not fall back after a failed proof. The new FS includes, linker and build
support can stay disjoint from the new cold/CFG/preview modules. An integrated
source commit and actual CLI would require its own reviewed acceptance; this
receipt is not evidence for that unbuilt combination.

Keep the optional pack in an independent release staging step with fixed tool
identity, raw input bytes and paths, positive and negative COFF shape, and a
maintainer-approved immutable input receipt. Preserve ordinary asset selection.
If signed releases are wanted, attach a detached publisher signature to the
versioned provenance outside the six-line consumer input, and have the
packager verify it against an established trust root before provisioning.
Do not reinterpret an unsigned object hash as a signature, regenerate an
allow-list from the files being loaded, or install either package over the
ordinary SDK. Unsupported or unprovisioned explicit requests still fail closed.

Do not require fresh ML64 bytes to match these approved bytes. A read-only
comparison of the measured 532-byte stack with the older 520-byte stack found
the same 35-byte `.text$mn` payload (SHA-256
`5CE18ED85C2A3977B464813DFC054DB11FBADFDEE7297F90673D81F8308363B5`).
The COFF timestamps differed (1797317289 versus 1797311332), and
`.debug$S` embedded different absolute output locations (172 versus 160
bytes). For now release the reviewed exact assembled object and independently
bind its raw assembler source; do not substitute a newly built stack or
normalize it behind the pin. A later deterministic producer must demonstrate
independent reproduction of all bytes, account for both timestamp and path
metadata, and be reviewed before changing the agreed input producer or ABI.
