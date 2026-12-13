# stdlib-uri — uri [partial]

## Purpose

Define the optional uri package, its data boundaries and failure behavior. Pending consolidated verification.

## Requirements

### Requirement: Escaped segments and form pairs

The built-in Wang package uri MUST use UTF-8 octets for percent encoding. A component leaves only ASCII letters, digits, dash, dot, underscore and tilde unescaped. Form encoding uses plus for spaces and the safe set of letters, digits, star, dash, dot and underscore. Decoding MUST reject malformed escapes and invalid UTF-8 without returning partial data. Form parsing MUST split raw delimiters before decoding, preserve pair order, duplicates and missing equals, ignore empty segments and enforce a caller-supplied pair bound.

#### Scenario: Repeated keys and escaped separators
- **WHEN** parsing x=a%26b&x=+&flag
- **THEN** the values are a&b, one space and an empty string, and flag has no equals sign

#### Scenario: Late invalid value
- **WHEN** a valid field precedes a percent-encoded surrogate
- **THEN** the result reports invalid_utf8 and contains no pairs

### Requirement: HTTP references and resolution

The package MUST parse ASCII HTTP(S) URLs and relative references without performing I/O. It SHALL preserve raw escapes, explicit empty query and fragment, host spelling and explicit port. Authority syntax is restricted to DNS-style names, IPv4 and bracketed IPv6 with optional decimal port 0..65535. Credentials, backslashes, controls, malformed escapes and unsupported schemes MUST fail. Resolution against an absolute base SHALL handle network paths, merging, literal dot segments, repeated slashes and inheritance of the query only for an empty path with no query marker. Fragments never inherit.

#### Scenario: Encoded slash and empty query
- **WHEN** resolving ../x%2Fy? against https://example.test/a/b/c?q=1#old
- **THEN** the result is https://example.test/a/x%2Fy? without a fragment

#### Scenario: Invalid authority
- **WHEN** the authority has an invalid IPv6 literal or port 65536
- **THEN** parsing returns a failure without a usable address

### Requirement: Package isolation

The uri and utf8 packages MUST be embedded as Wang source, with uri importing utf8. They MUST NOT require socket or filesystem permissions, replace an external package or be loaded by an unrelated application.

#### Scenario: Denied dependency
- **WHEN** an application permits uri but denies utf8
- **THEN** checking the import fails with E_MODULE_DENIED naming utf8
