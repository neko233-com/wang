## Decisions

- Reuse the VM's established lowercase hexadecimal display and wrapper text. The native representation consumes the same checked byte text style and existing length/hex functions.
- Interpret interpolation as a stream of literal/static or checked value operands, left to right. Native retention follows the same operands.
- Each text conversion is a snapshot of the current window bytes. Native owns and frees temporary rendered text, never the source buffer or view.
- Do not extend support to arbitrary object/handle formatting, FFI pointer formatting, or optional Crypto module capabilities merely because a shared hex runtime primitive is reused.
