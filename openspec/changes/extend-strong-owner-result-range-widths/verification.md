# Verification

## First actual gate: rejected unsigned scope

The initial source `adaa6f2758cbf8e99da2bda58a1f10fd6f9ca1ba` (tree `4925762a5405ec6af5954f89ac6004357cfb7269`, parent `1d6cef46390477976e74488efe716dc2f54c09f4`) ran exactly five named `wang-aot --lib` tests, and passed **3/5**. The prior signed-64-bit structural check, the rejected-shape ownership proof, and the mixed-bound checker control passed. The four-width checked admission and structural tests failed: the ownership plan refused the fixture and ordinary Win64 compilation reported `AOT does not support ownership reassignment`. Static review located the unsigned barrier at the private signature's scalar gate and the independent copied-value predicate. This is not a runner failure and is not evidence of unsigned cleanup support.

Foshan Windows Cargo PID 55228 exited 101 after 22,991 ms, enrolled before execution, both streams at EOF, with zero active processes and no forced cleanup. The following are SHA-256 hashes of the immutable first-run evidence:

| Evidence | SHA-256 |
| --- | --- |
| Gate | `C3FAA8F89883A64717B23533688380ECD855012AAD57FFF2DF253FCA8BA74881` |
| Requested five full names | `ED6BD942829381A99D79872458E68696953488EA6BAA32568F54AAE5CFC408C2` |
| Job | `035CC4536EDBA09EE116962B87EB6291DC0B8877B6A1DBF793A07FEF0A5DF6AE` |
| stdout | `BC7BAE86AF2D9296160244CC98924415A1FD26641E578B51AAA011F5ADACDEB7` |
| stderr | `85F053F60703D010EA7E4E471C52C4BD2C7807CC93804913B500DC079B9CABE1` |
| Actual compiler test executable | `90B9921D34CFFBC113C5F622304B92D3FC11029712AA06C9F5999DA5B58B96F0` |
| Its dependency file | `61F16B31EF30CAEBB2B30929E19D349408ACFD24A299DF477FD5FDB9D05C7AF3` |
| Frozen artifact index | `DCFD7B255A12457EBF831EB265039C5802F97083D9CEA1BFA4CC2AF8ACC0AC75` |

## Signed-only correction

The correction retains exact bound pairing for int32/int64 and excludes unsigned widths. A separate affected-only run on source `6c05020703de1fdc9a67608584d5a2c97e60812d` (tree `a98f2cc90dc9f9334f09eaeb0665ae165bb9a115`) passed **3/3**, with 127 filtered out:

- `local_strong_range_width_binds_both_checked_endpoints_and_one_result_site`
- `local_strong_range_width_emits_signed_edges_with_the_same_cleanup`
- `local_strong_range_result_does_not_admit_a_second_site_or_other_loop_shapes`

The ordinary Win64 compiler test inspected the actual signed cursor and preserved both cleanup exits and cancellation before entering the body. The uint32/uint64 controls had checked unsigned range types but did not acquire the owner Result plan. The unaffected original signed-64-bit structural test, mixed-bound diagnostic, and non-range control were not replayed. This pass does not turn the earlier 3/5 run into a green aggregate run, and does not claim unsigned support.

Foshan Windows Cargo PID 109144 exited 0 after 7,843 ms, enrolled before execution with both streams at EOF, zero competing heavy roots at launch, and natural active count zero. No forced cleanup occurred.

| Evidence | SHA-256 |
| --- | --- |
| Gate | `F1BE35A119E581E2F15A1D18566FB7A3A6F7BB46BC168B41E7F97D2E097EBAB5` |
| Requested three full names | `CBE61AF4122B2DA1D86BD436FBD54297F052ADFCA75F37A5E8252C3FED777E13` |
| Job | `15E6B6643DC37D41358633F52AEE59474649F1A0E7DDB6A420EEF55FEFFDD81C` |
| stdout | `4602532E894271D691DEE1E9DD2D6CE03AD361EB708322C62E7E016CD1842D07` |
| stderr | `6A967072F617C28EC108BB289087B01855430F883137E583B678434494DD552F` |
| Actual compiler test executable | `E8BBD71FDEE1F038BA42453261B00497B0CC0300A3DBDEF6D81CB1F0A7F91B0E` |
| Its dependency file | `61F16B31EF30CAEBB2B30929E19D349408ACFD24A299DF477FD5FDB9D05C7AF3` |
| Frozen artifact index | `DCF3A83A32C8958FBD1D3654B06269322512349AF208E8004E9E03D55F086182` |
| Receipt | `38D63BE519430BA65725109005F043A346BD17D5395B2433CD011F7D74E6A5CF` |

No Wang program was run for this follow-up. The healthy source, source-free cold ABI2, real Win64 executable and change-specification validation remain pending.

## W73 integrated verification

The frozen default Windows x64 CLI from `73302f07f9cad83373cb2992393fb5e0e5166cae`
(tree `a762f00df36daea95988bef8e3c6b92f0c5b6863`) passed five healthy steps
and one dedicated strict check. Source VM, a genuine source-free ABI 2
directory and the actual self-linked, plugin-free AMD64 PE printed the
same 40 bytes, SHA-256
`9231FA801904CB81184877EB21AE4CEC00169194795A9471D92242693DD75718`.
The ABI 2 archive contains one exact signed fixture, no required caps,
no linked archives and the default empty policy; the cold route wrote
only its normal install notice. Both explicit signed widths exercise
success, an ordinary second-iteration Err and empty ranges. Unsigned
ownership admission did not ship. Both original compiler receipts, the
first 3/5 and affected signed-only 3/3, are kept separately above.

All six owned Jobs were started under the guard, returned 0, reached
both EOFs and ended naturally at Active 0 without forced cleanup.
Actual ABI 2 SHA-256
`1B8B9FC254FBCB7A72B35AB97A7CF39CC6FE46A3ABE01022DA2D6518439BF850`;
actual PE `166A6B7BAAF82DAC8D1EE14DB09C5C23439CF79B6C645071364E3E49E28BA6EF`.
Consumer receipt `21638C31B6427DA545770F0687A5CC599F210AF8B12FBE326AB4994EE73ADD63`.
The canonical ownership-memory spec passed independently at the W73 docs tree.
