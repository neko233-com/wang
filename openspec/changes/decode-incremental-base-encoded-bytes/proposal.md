## Why

Long binary values in text streams currently need a single complete buffer before strict Base32/Base64 decoding. Pipeline callers can already hand off byte windows but cannot safely retain only one final quantum or cap cumulative work across chunks using the existing codec.

## What Changes

- Add opt-in, Wang-native **Codec.decoder(max_wire_bytes, max_decoded_bytes)** for one ordered value.
- Feed selected caller windows, return newly decoded complete groups, and finalize the last group explicitly.
- Keep existing one-shot codec, alphabet and padded/unpadded selection unchanged. Add no capability or host stream dependency.

## Capabilities

### New Capabilities

- **stdlib-baseenc**: Incremental bounded Base32/Base64 byte decoding.

### Modified Capabilities

None.

## Impact

Affects the Wang **baseenc** library, focused tests, and this specification. No I/O, archive, Rust primitive or module-policy change.
