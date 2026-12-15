## Context

`crates/wang-core/src/builtins.rs` converts a serde_yaml value to serde_json. The locked serde_yaml 0.9.34 reader's `parse_bool`, `digits_but_not_number`, `visit_int` and `visit_untagged_scalar` distinguish six Boolean spellings, integer zero, signed decimal input and zero-padded text. Its value model has signed and unsigned integers. The native runtime has a signed integer slot, not a general unsigned JSON number. R6 describes the VM; the flat native subset here covers the overlap and reports a conversion error rather than approximating a larger decimal.

## Decisions

1. Limit the change to the existing unquoted value window in `wang_yaml_parse`. Compare all bytes of a Boolean candidate. Classify a complete signed decimal before accumulating anything, so a text suffix or a padded code remains text. The separate R17 double-quoted path does not re-enter classification.
2. Use `t_json_bool` and `t_json_int` for flags and zero. YAML negative zero is an integer; JSON negative zero stays a boxed float. Skip a leading plus for nonzero decimals and use the same checked `jp_number` window as JSON, with full consumption required. No prefix, dot or exponent reaches its floating path from YAML. Its magnitude check handles the asymmetric lower endpoint without signed overflow.
3. Inline integers in [−2^61, 2^61−1] have low bits 10. Other signed integers use the existing wide box, tag 7. Guard that allocation before writing the box. A successful integer or boxed float is never a zero slot, including JSON negative zero. The numeric parser therefore rejects a zero result. JSON null has its own branch. A standalone `wang_fail` exits; the test wrapper may return and retains the first cause. Propagate failure before inserting the field or returning a partial mapping. This is not a new memory-management or global allocation-failure contract.
4. `wang_map_set` stores the produced value unchanged. Existing JSON snapshots, getters, scalar stringification and classifying the root need no API change. The digit scan is linear with constant parser state and no second document buffer.

## Scope and migration

A decimal outside signed 64 bits is unsupported by the native reader, not necessarily invalid on the VM. Quote such identifiers and read them as strings. This does not expand support for floats, alternate radices, null, tagged syntax, comments on ordinary scalars, complex documents, YAML writing or the Wang-authored yamlconfig library. No inference about general UTF-8 validity is made from this slot correction.
