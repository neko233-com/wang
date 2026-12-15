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

The correction retains exact bound pairing for int32/int64 and excludes unsigned widths. The signed positive fixture, signed structural coverage and unsigned rejected-shape proof are **not yet revalidated**. The old green structural and mixed-bound controls are unchanged; no consumer or specification gate was run for this correction.
