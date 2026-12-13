# stdlib-baseenc — canonical Base-N encodings [partial]

## Purpose

Define strict, reversible conversion between bytes and ASCII text in the optional Wang package baseenc. Written, pending consolidated verification.

## Requirements

### Requirement: Canonical Base32 and Base64 on bytes

The optional Wang package `baseenc` MUST expose standard Base64, URL-safe Base64, Base32 and extended-hex Base32 as separate codecs. The padding policy MUST be chosen explicitly. The encoders SHALL preserve arbitrary bytes including zero and invalid UTF-8. Encoded data MUST be ASCII with no line wrapping.

#### Scenario: Binary data crosses text channels

- **WHEN** encoding octets FB FF with unpadded Base64URL and padded Base32
- **THEN** the outputs are `-_8` and `7P7Q====`; decoding restores both original octets

#### Scenario: Strict alphabet and shape

- **WHEN** decoding a foreign alphabet, lowercase Base32, whitespace, interior padding, redundant or missing padding, an impossible digit count or nonzero unused bits
- **THEN** reject the spelling without returning any partial bytes; the code and zero-based absolute byte offset identify the failure

### Requirement: Bounded conversion and isolation

The package MUST validate each (offset, length) byte window without wrapping, measure encoded length with checked narrowing, and check the caller's decoded byte limit before allocating the output. Inputs MUST remain unchanged. Neither the text-only Crypto API nor database, filesystem or transport packages may be required.

#### Scenario: Oversized message

- **WHEN** the selected window would decode to more bytes than the provided limit
- **THEN** decoding fails with `limit_exceeded`, returning an empty buffer, not a shortened message

#### Scenario: Distribution and policy

- **WHEN** an app imports only `baseenc` through an alias
- **THEN** package authorization uses its original name, the archive requires only that package, and VM, Cranelift and wang2cpp consume the same Wang source
