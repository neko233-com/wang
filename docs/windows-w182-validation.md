# W182: Win64 Float64 text grammar and early refusal

The dynamic native parser validates the entire trimmed token before numeric conversion. It recognizes complete ASCII decimal tokens and signed inf, infinity, and nan classes. Malformed input reaches the existing runtime failure boundary. Valid decimals outside the fast range retain the existing fallback. This is not full native/VM agreement on rounding, overflow, underflow, or NaN payloads.

Foshan Windows x64: two focused VM tests, one AOT lowering check and three link-only checks passed. Three source-free native images then ran once each in parallel. The positive image emitted 141 expected bytes and exited 0. Both malformed probes emitted only the pre-conversion stdout marker and exact f64 refusal diagnostic and exited 1, without reaching the continuation. All native processes were reaped. Temporary execution copies were removed; original files and evidence were kept.

Measured source tree: af044ad3e12aad90dc75ab914bdf04b898e97858. The regular Win64 Types component was rebuilt and pinned to the three links; no generated object was added to Git. No full regression, hosted CI, MSI, soak, cross-platform validation, or formal sign-off was performed. Overall estimate remains 79.30%; complete foundation contracts remain 7/25.
