## 1. Implementation

- [x] Reuse checked call operands for ordinary extension interface argument proof without expanding unknown callers.
- [x] Add checker-only equivalence, argument/receiver, order, and compatibility tests.

## 2. Verification

- [ ] Run the new `global_extension_initializer_arguments` and adjacent pure-checker `global_interface_parameters` targets only.
- [ ] Validate this change and canonical `language-core` in strict mode.
