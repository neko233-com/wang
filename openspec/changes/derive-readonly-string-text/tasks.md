## 1. Implement

- [x] Admit direct readonly string fields in generated text formatting without changing the JSON gate.
- [x] Reuse ordinary checked interpolation and preserve handwritten precedence.

## 2. Targeted verification

- [x] Run the exact owned Windows `win64_native_equals_derives_readonly_utf8_fields_only` fixture; compare raw UTF-8, empty and NUL-containing text and verify a repeated read preserves the source.
- [x] Confirm matching handwritten formatting wins and unsupported fields fail without changing the prior PE.
