## Planned Windows proof

Use a single approved default Windows CLI embedding the exact `uri` and unchanged `utf8` Wang sources. This source-only candidate is **not yet verified** by the Wang compiler, Windows PE or OpenSpec strict.

- Run `wang run main.wang` for a copy of [`uri-decode-sized.wang`](../../../tests/fixtures/uri-decode-sized.wang) in a fresh private directory. Build once with `wang build-lib main.wang -o app.wanglib`. Check exact ordinary ABI 2, three original sources `main.wang`, `deps/pkg0/uri.wang`, `deps/pkg0/utf8.wang`; exactly the directed links main→uri and uri→utf8; exact required capabilities `uri,utf8` and empty default policy. Then `wang run app.wanglib` where only the archive exists with its own empty CLI home.
- In a different directory `wang build main.wang --no-plugins -o native`, require real self-linked AMD64 PE32+, then execute `main.exe` from its own source-free directory. Count actual Windows process outcomes under bounded jobs; all three stdout streams match the same exact UTF-8/ASCII oracle, with empty application stderr (only the archive installation notice on the cold runner).
- Optionally run only untouched [`order_link.wang`](../../../examples/order_link.wang) once on that same CLI. No DNS, sockets or external endpoints: it only prints a URL and its values. Run `openspec validate size-uri-decoder-buffer --strict` only after approval. No claims for throughput, global memory, unsafe inputs or other platforms.

Independent expected bytes: decode percent patterns using ECMAScript `decodeURIComponent` (with explicit complete `%HH` validation first), split form structure before that decode, apply form-plus and output escaping separately, and hex-encode UTF-8 via `encodeURIComponent`. Output is 15 ASCII lines, each LF-terminated, 369 bytes total, SHA-256 FBE5EA574606E72108882C7B042BD99D897472968D8034626D8892902081550B. No terminal control characters are emitted.

```text
mix:ok:e88cb600efbbbff09f8db52b2b253246
plain:ok:65cc81f09f8db5
plus:ok:746561202b263d
empty:ok:
shape:bad_escape:
utf8:invalid_utf8:
form:7:tag=a%26b&tag=+%2B&tag=%252F&empty=&flag&=v&x%3Dy=a%3Db
tags:6126627c202b7c253246
empty-form:0
edge:bad_escape:0
earlier:invalid_utf8:0
key:bad_escape:0
limit:too_many_pairs:0
earlier-limit:bad_escape:0
negative:invalid_limit:0
```

The optional unchanged consumer has two LF-terminated lines, 91 bytes, SHA-256 5CF559C556CB8AD7CA277D7F3C9777B60D6E15F24271C217C8E9BDC7C9B31BCF:

```text
https://shop.test/v1/orders/%E8%8C%B6%2F42?tag=new+arrivals&tag=C%2B%2B
new arrivals | C++
```

## W74 integrated verification

The same frozen CLI from `d1164ebd48b5b38e19f674fafec2b9930482caca`,
tree `645c8b5a52faf734f9e43336755de1caa98e720e`, passed the focused source
program, a genuinely source-free ABI 2 archive and a fresh Win64
no-plugin program against the independent 15-line, 369-byte output
(SHA-256 `FBE5EA574606E72108882C7B042BD99D897472968D8034626D8892902081550B`).
The archive carries exactly the original three source bodies, the
two `main -> uri -> utf8` package edges and only the required `uri` and
`utf8` capabilities. All six actual jobs passed, including the
independent strict check and one untouched `order_link` control at
the original 91 bytes. All jobs were owned before execution, reached
dual EOF and drained naturally to zero. The canonical URI spec was
checked separately.

Functional receipt SHA-256
`E36CA4B64A209E79F85014FB4BC6115E5F81D969245CDA535C3705AB6408E49C`;
sorted receipt index
`5D10255364BF64A9328E7005ED8CEED9039C884FFF020541E52439F9E315D00D`.
This is not a throughput or zero-allocation claim and used no network.
