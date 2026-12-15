# Windows response gate (pending)

Use [the in-memory fixture](../../../tests/fixtures/http-response-bytes.wang), not the router server. No client, bind or socket operations. Use only a fresh candidate incorporating the fixed header lengths. Share the approved six-input TypesOnly and default CLI from [the quoted scalar gate](../validate-native-yaml-quoted-scalars/validation.md) after updating the measured marker for this C delta. Never launch an earlier binary or recompile the CLI for this group.

In fresh, non-elevated local scratch, copy the fixture unchanged to main.wang. Remove inherited WANG_* variables, use a fresh home per invocation, and pre-enroll each process in a dedicated Windows Job before execution. Use 30 s for the link and 20 s otherwise. Record root PID/start, both streams through EOF, exit, cleanup and zero active members in a finally path. Stop on first failure. Save all input and artifact hashes.

```text
wang run main.wang
wang build-lib main.wang -o app.wanglib
wang build main.wang --no-plugins -o native
wang run app.wanglib
<verified native image>
wang format tests/fixtures/http-response-bytes.wang --check
openspec validate fix-native-http-response-lengths --strict
openspec validate stdlib-platform --type spec --strict
```

Require a single matching entry in wanglib/1 ABI 2, an actual AMD64 PE32+ with bin-aot metadata and an independent cold directory containing only the archive, no source on the entry path. Each execution must exit 0 with no stderr except the cold install notice. Compare the complete raw stdout, not a trimmed substring.

Independent oracle: status/reason = 200 OK, 200 OK, 404 Not Found, 204 No Content, 201 Created, 200 OK. Construct CRLF-delimited ASCII headers from the fixture media and fixed byte counts 2, 14, 9, 0, 7, 12, then the exact UTF-8 body (last suffix after 00 retained). Compare against lowercase UTF-8 hex lines terminated by LF. Reject any extra NUL or padding, wrong CRLF, scalar-count length or lost body byte. Expected 1204 output bytes:

```text
485454502f312e3120323030204f4b0d0a436f6e74656e742d547970653a20746578742f706c61696e0d0a436f6e74656e742d4c656e6774683a20320d0a436f6e6e656374696f6e3a20636c6f73650d0a0d0a6f6b
485454502f312e3120323030204f4b0d0a436f6e74656e742d547970653a206170706c69636174696f6e2f6a736f6e0d0a436f6e74656e742d4c656e6774683a2031340d0a436f6e6e656374696f6e3a20636c6f73650d0a0d0a7b22706c6179657273223a5b5d7d
485454502f312e3120343034204e6f7420466f756e640d0a436f6e74656e742d547970653a20746578742f706c61696e0d0a436f6e74656e742d4c656e6774683a20390d0a436f6e6e656374696f6e3a20636c6f73650d0a0d0a6e6f7420666f756e64
485454502f312e3120323034204e6f20436f6e74656e740d0a436f6e74656e742d547970653a20746578742f706c61696e0d0a436f6e74656e742d4c656e6774683a20300d0a436f6e6e656374696f6e3a20636c6f73650d0a0d0a
485454502f312e312032303120437265617465640d0a436f6e74656e742d547970653a20746578742f706c61696e3b20636861727365743d7574662d380d0a436f6e74656e742d4c656e6774683a20370d0a436f6e6e656374696f6e3a20636c6f73650d0a0d0ae78cabf09f9982
485454502f312e3120323030204f4b0d0a436f6e74656e742d547970653a206170706c69636174696f6e2f6f637465742d73747265616d0d0a436f6e74656e742d4c656e6774683a2031320d0a436f6e6e656374696f6e3a20636c6f73650d0a0d0a6100620d0ae78cabf09f9982
```

This is not evidence for streaming, serving, request validation, other platforms or a general proof of string ingress.
