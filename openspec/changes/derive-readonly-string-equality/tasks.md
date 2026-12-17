## 1. Implement

- [x] Admit direct readonly strings only for existing generated Equals.
- [x] Preserve handwritten precedence, runtime scope, and other derives.

## 2. Targeted verification

- [x] Run the exact owned Windows `win64_native_equals_derives_readonly_utf8_fields_only` fixture.
- [x] Check UTF-8/NUL comparison, existing integer comparison, handwritten precedence and malformed/unsupported publication refusal.
