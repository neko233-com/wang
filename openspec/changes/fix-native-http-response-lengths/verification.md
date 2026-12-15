# In-memory response construction on Windows

[Planned commands and reference bytes](validation.md) stayed unchanged (SHA-256 `BD3406BEAA7ADAC0D60D12AAA66E2B6C808348DBDFEB8813915A73D2B63DF245`). Measured source `212e00665d1ca9cb1f3512bf0ead4e78c26b49da`, tree `6320d9a985dd23cf111a3dcb97b83c94dc929490`. The tested physical runtime_types.c SHA-256 is `6714C7E47A019A4478FFC4CF8284E83F9E06AFF50B1EA8EFC110F5FBE4CA08BA`, Types marker suffix `98a4f1389098bc3d3ab84f0f8208add14ac07cb204690ff2f97cca201bfa4e98` and regenerated Types SHA-256 `F2488D95F3526503684B7DA0116109139B76C72FF1E49DBE2316B2293CE95B56`.

## Results

- [Consumer](../../../tests/fixtures/http-response-bytes.wang) SHA-256 `12641878B8E0CF1589164CEBC1A21B840AABC80B64DFFFAAA2929A1CBC9F73EA`. Source VM, source-absent wanglib/1 ABI 2 and real self-linked AMD64 PE32+ each exited 0 with **six lines / 1,204 bytes** of LF-terminated hex. All matched the independent host oracle and the frozen reference byte for byte. Output SHA-256 `494DC1395E3C67F596B42E227242EB99D7874E2583B4E2131FB3438952E9BDBF`.
- Three ordinary response values from the router example, an empty body, multibyte text and an embedded NUL plus CRLF and multibyte suffix produced byte counts 2, 14, 9, 0, 7, 12. Header bytes contain exact separators and no C terminators. No server, request or socket was used.
- Archive contained the exact entry only, 890 bytes, SHA-256 `84C710D42E08C949A8268F40B5F703CC1180F66F797786764388BE97D2F6E80B`. Cold directory contained only the archive after moving the source copy away. PE 9,728 bytes `860765413EBEF36D330781F87A72DAF130097DD46DD38507CA77A7D2C8A37DFB`; pack manifest `352C56E54FEF47913032E8109289F3814C4C8F99532CD08D28A0FE9A845D6E86`.
- Fixture format, strict `fix-native-http-response-lengths` and `stdlib-platform` passed. This does not test network transport, serving, header policy, complete HTTP conformance or other platforms.

See [shared Windows evidence](../validate-native-yaml-quoted-scalars/verification.md#shared-windows-evidence) for CLI, launchers and both frozen indexes. This fixture used eight of the 35 naturally drained consumer Jobs (five build/run, one format, two strict), not an additional run. The one Types build had a separate verified compiler-helper cleanup. No Any or general strings sign-off.
