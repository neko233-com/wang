# Official libraries

Wang delivers official capability through two channels.

Future libraries (Postgres, ORM, MongoDB, Kafka client, message queues) and their
blocking prerequisites are planned in
[`library-roadmap.md`](./library-roadmap.md).

## 1. Built-in packages

Built-in packages are embedded in the compiler and VM with `include_str!`. They
are imported like any module but require **no `wang.toml` dependency**, and the
same Wang source is used by the interpreter, native AOT, Wasm bundles, and
`.wanglib` archives.

| Package | Import | Source | Tests | Status |
|---|---|---|---|---|
| `datetime` | `import datetime;` | `crates/wang-core/stdlib/datetime.wang` | `crates/wang-core/stdlib/tests/datetime.wang` | implemented |
| `cron` | `import cron;` | `crates/wang-core/stdlib/cron.wang` | `crates/wang-core/stdlib/tests/cron.wang` | implemented |
| `cli` | `import cli;` | `crates/wang-core/stdlib/cli.wang` | `crates/wang-core/stdlib/tests/cli.wang` | implemented |

```wang
import datetime;
import cron;
import cli;

fn main() {
    let now = datetime.now();
    io.println(now.format("yyyy-MM-dd HH:mm:ss"));
    io.println(cron.next("*/15 * * * *", now.to_epoch_ms()));
    io.println(cli.bold("wang"));
}
```

The registry is `crates/wang-core/src/builtin_packages.rs`. Resolution order for
`import name;` is: project source, built-in package, then declared `wang.toml`
dependency. A project file with the same module name wins, which keeps local
overrides possible.

Details: [`datetime.md`](./datetime.md), [`cron.md`](./cron.md), [`cli.md`](./cli.md).

## 2. External libraries

Optional libraries live in **independent Git repositories**, not in `crates/`
and not as Git submodules. The parent repository tracks only the catalog
(`libraries/libraries.json`), the human index (`libraries/README.md`), and the
sync scripts.

This keeps each library free to own its issues, tags, CI, and release cadence
while consumers pin it through `wang.toml` exactly like a Go module.

### Why not submodules

A game project may pin `wang-redis@v0.1.0` while another team tracks `main`. A
submodule records one commit for every consumer and makes switching between
library versions awkward. A plain Git dependency already supports tags,
branches, and local paths, so the parent repository only needs a catalog.

### Catalog

Entries marked `local-only` have no reachable GitHub remote yet: there is no published tag, and the current version lives in that library's own `wang.toml`.

| Repository | Tag | Status | Interpreter | AOT | Purpose |
|---|---|---|---|---|---|
| `wang-redis` | `v0.1.0` | implemented | yes | yes | RESP2 client over TCP: strings, hashes, lists, keys, scan, pipeline, offline RESP codec |
| `wang-cache` | `v0.1.0` | implemented | yes | yes | In-process TTL cache with optional LRU capacity |
| `wang-guava` | `v0.1.0` | implemented | yes | yes | Guava-style strings, preconditions, collections, stopwatch, token-bucket limiter |
| `wang-orm` | local-only | partial | yes (DDL/CRUD/memory) | yes (DDL/CRUD/memory) | Metadata-driven ORM: entity metadata, DDL, add-only migrations, CRUD SQL, sessions over pg/mysql, raw SQL; no relations or lazy loading |
| `wang-pg` | local-only | partial | yes | yes | PostgreSQL wire client: startup, SCRAM-SHA-256, simple query text results; no TLS or extended protocol |
| `wang-mysql` | `v0.1.0-alpha.1` | partial | yes | yes | MySQL wire client: handshake, native / caching_sha2 fast auth, COM_QUERY text results; plus SQL builders |
| `wang-kafka` | local-only | partial | yes (codec) | yes (codec) | Kafka wire codec: primitives, CRC32C, request frames, record batch v2, response decoding; no TCP client |
| `wang-jwt` | local-only | implemented | yes | yes | JWT HS256 signing, verification, claims helpers, base64url codec |
| `wang-id` | local-only | implemented | yes | yes | Snowflake IDs with injectable clock, rollback clamping, parse helpers, Base62 |
| `wang-csv` | local-only | implemented | yes | yes | RFC 4180 CSV parse/stringify: quoted fields, CRLF, BOM, object rows |
| `wang-mail` | local-only | implemented | yes | yes | MIME message builder (RFC 2047 header, base64 body, dot stuffing) and SMTP commands |
| `wang-prometheus` | local-only | implemented | yes | yes | Prometheus text-format registry: counters, gauges, histograms, labels |
| `wang-bytemsg233` | local-only | partial | yes | yes | bytemsg233 wire subset: varint, zigzag, field header, length-delimited strings/bytes, fixed32/64; no schema compiler or codegen |
| `wang-qcp` | local-only | partial | yes | yes | QCP packet frame codec aligned to qcp-lib-go with CRC32 IEEE; UDP transport, ARQ, session and multi-path blocked |
| `wang-url` | local-only | implemented | yes | yes | URL parse/build, percent escape/unescape and query encoding/decoding |
| `wang-base64` | local-only | implemented | yes | yes | Standard and URL-safe Base64 codec with shape validation |
| `wang-semver` | local-only | implemented | yes | yes | Semantic version parse, compare and validity check |
| `wang-retry` | local-only | implemented | yes | yes | Exponential/linear backoff planning with optional jitter; does not sleep |
| `wang-pool` | local-only | implemented | yes | yes | Generic idle/leased object pool with FIFO handout and idle/leased accounting |
| `wang-ringbuffer` | local-only | implemented | yes | yes | Fixed-capacity overwrite ring buffer, FIFO pop/peek |
| `wang-bloom` | local-only | implemented | yes | yes | Bloom filter, configurable capacity and false-positive rate |
| `wang-validation` | local-only | implemented | yes | yes | Email/URL/phone/numeric/range validators and validation result records |
| `wang-log` | local-only | implemented | yes | yes | In-memory structured logger, levels, derived fields and record formatters |
| `wang-otel` | local-only | partial | yes | yes | OTEL metrics (counter/gauge/histogram) and spans with OTLP-ish JSON serializer; OTLP network export blocked |
| `wang-timeutil` | local-only | implemented | yes | yes | Duration parse/format, leap-year and days-in-month helpers |
| `wang-uuid` | local-only | implemented | yes | yes | UUID shape validation, version/variant inspection and generator wrappers |
| `wang-http` | local-only | partial | yes | yes | Request/response builders, segment router and descriptors; offline-testable, no live socket |

"Implemented" means the listed surface has tests and both the interpreter and
AOT smoke pass. It does not mean every feature in the library's README is
present; `partial` and planned items are stated there.

`libraries/wang-datetime`, `libraries/wang-cron` and `libraries/wang-cli` are
frozen historical mirrors of built-in packages. They are excluded from the
external catalog, from `scripts/sync-libraries.*`, and from
`wang task test-libraries`. New work goes to `crates/wang-core/stdlib/`.

### Consuming a library

Remote tag:

```toml
[dependencies]
redis = { git = "https://github.com/neko233-com/wang-redis", tag = "v0.1.0" }
```

Local checkout during development:

```toml
[dependencies]
redis = { path = "../libraries/wang-redis" }
```

```wang
import cli;
import redis;

fn main() {
    io.println(cli.bold("wang"));
}
```

`wang get` resolves transitively and pins commits in `wang.lock`. There is no
private registry and no opaque protocol; any reachable Git server works,
including an intranet Gitea/GitLab.

### Sync

The parent repository does not vendor library contents.

```powershell
# Clone missing repositories; leave existing worktrees untouched.
.\scripts\sync-libraries.ps1

# Fetch and fast-forward existing repositories.
.\scripts\sync-libraries.ps1 -Pull

# Fail instead of warning when a remote is missing.
.\scripts\sync-libraries.ps1 -Strict
```

```bash
./scripts/sync-libraries.sh
./scripts/sync-libraries.sh --pull
```

Each child directory is a normal Git repository with its own `origin`. The
external repositories published on GitHub carry `main` and a version tag; the
rest are local-only until their first authorized push. Consumers can pin a tag,
a commit, or a local `path`. A missing remote still produces a warning and
leaves local work intact.

### Library rules

- Every repository has `wang.toml` with `entry = "src/lib.wang"`.
- Tests live in `tests/` and run with `wang test tests/<file>.wang -j 4`.
- Production code never imports a sibling library through a relative path.
  Use a declared Git or path dependency so the repository stays cloneable.
- A library that cannot work on a backend must say so in its README and in
  `libraries/libraries.json`. Silent success is forbidden.
- AOT support is part of the definition of done for pure Wang libraries.
  A library that depends on an interpreter-only builtin must be marked
  partial until the runtime gap is closed.
- A capability that every Wang project needs belongs in the built-in packages,
  not in an external repository.
- Public API changes follow semantic versioning. Tags are `vMAJOR.MINOR.PATCH`.

### Verification

From the parent repository:

```powershell
wang task test-builtin
wang task test-libraries
wang task aot-libraries
```

`test-builtin` runs datetime 7, cron 5, cli 3 and stopwatch 4 tests. `test-libraries` runs
the 154 external library tests: the existing 97 (redis 6, pg 5, mysql 9, cache 7,
guava 6, orm 7, kafka 10, jwt 5, id 6, csv 7, mail 8, prometheus 6, bytemsg233 11,
qcp 4) plus 57 new offline utilities (url 5, base64 5, semver 5, retry 4, pool 3,
ringbuffer 4, bloom 3, validation 5, log 4, otel 5, timeutil 4, uuid 4, http 6).
`aot-libraries` builds and runs the AOT smoke for the built-in packages plus all
external repositories; the wang-pg, wang-mysql and wang-orm smokes cover codecs,
SQL generation and offline auth vectors, not a live connection. A real Postgres
loopback was run manually against `wang-pg` and `wang-orm` on 2026-12-07; no
MySQL server was available locally.

Smoke programs must print newline-free payloads (hex, numbers, labels) when
they carry CRLF. Three backend gaps are known and deliberately avoided rather
than hidden:

- AOT stdout on Windows translates `\n` to CRLF (and turns an existing `\r\n`
  into `\r\r\n`), so a byte diff of raw wire frames fails even when the library
  bytes are correct.
- The interpreter prints a JSON string value with quotes; AOT prints it bare.
  Smoke output therefore goes through `json.as_string` / `json.as_i64`.
- `string.substr` is character-indexed in the interpreter and byte-indexed in
  AOT. Libraries that parse byte-length protocols keep their slicing on ASCII
  (hex, base64, CRLF headers), and `wang-mail`'s ASCII check walks the hex form
  instead of slicing multibyte text.

### Adding a library

1. Decide whether the capability is universal. If every project needs it, add a
   built-in package under `crates/wang-core/stdlib/` and register it.
2. Otherwise create the repository with `wang.toml`, `src/lib.wang`, `tests/`,
   and a README that states scope and non-goals.
3. Add it to `libraries/libraries.json` with remote, status, and purpose.
4. Add it to the catalog table in `libraries/README.md` and this document.
5. Run `wang check`, `wang test`, and the AOT smoke for the library.
6. Verify a consumer can resolve it with both `path` and `git` dependencies.

## Current boundaries

- `wang-guava` is string/collection helpers plus a deterministic token bucket.
  It is in-process and not a distributed limiter; `camel_to_snake` is
  ASCII-oriented, not full Unicode case mapping.
- `wang-pg` speaks the v3 simple-query protocol over plain TCP with SCRAM-SHA-256
  and no channel binding. TLS, the extended protocol (binary parameters),
  `COPY`, `LISTEN` and pooling are not implemented. Every value arrives as text.
- `wang-mysql` speaks protocol 10 with `mysql_native_password` and the
  `caching_sha2_password` fast-auth path only. A server demanding full
  authentication is rejected explicitly; prepared statements, TLS, compression
  and pooling are not implemented.
- `wang-orm` is metadata-driven, not annotation-driven: Wang has no source-level
  attribute reflection, so entities are declared with a builder. It generates
  DDL/CRUD SQL and runs it through `wang-pg`/`wang-mysql`, but has no relations,
  lazy loading, dirty checking, identity map or cascades. `sync` is add-only.
- `wang-redis` covers the RESP2 commands used by the library (strings, hashes,
  lists, keys, scan, pipeline). RESP3, cluster, Sentinel, transactions, Lua,
  Pub/Sub receive loops, connection pools, and binary-safe values are planned.
  Keys are encoded as raw strings, so untrusted keys must be validated.
- `wang-cache` is in-process only: no cross-process locking, no persistence, no
  background sweeper. Expiry is lazy and the empty string is the missing
  sentinel.
- `wang-kafka` ships the wire codec, not a client. `net.tcp_recv` returns a
  lossy UTF-8 `String`, so broker responses containing record batches would be
  corrupted; a real client needs a binary-safe `bytes` value or a hex
  transport. `wss://`-style TLS is not involved, but SASL is not implemented.
- `wang-jwt` implements HS256 only. RS/ES/EdDSA algorithms and JWKS fetching are
  planned; verification compares signatures in constant time but does not
  enforce `nbf`, and callers must check `exp` with `is_expired`.
- `wang-id` generates Snowflake IDs in-process. Node IDs are not coordinated
  across machines; two processes with the same node ID on the same clock will
  collide by design.
- `wang-csv` targets RFC 4180 text. It reads whole files as strings; there is no
  streaming reader, and delimiter/quote characters are fixed to `,` and `"`.
- `wang-mail` builds MIME messages and speaks enough SMTP to send them. It does
  not implement STARTTLS, OAuth2, attachments, or MIME multipart parsing.
- `wang-prometheus` renders the text exposition format. It is a registry, not an
  HTTP endpoint: serve `registry.render()` from your own handler, and there is
  no pushgateway or OpenMetrics protobuf support.
- `wang-otel` is the generic telemetry entry point. It keeps the OTEL signal
  model (metrics + traces) and serializes collected data to OTLP-ish JSON. It
  does not speak the OTLP HTTP/gRPC wire protocol: `export_http` is a
  `[partial]` stub that records the intended endpoint without opening a socket.
  Division of labor with `wang-prometheus`: `wang-prometheus` renders the
  Prometheus text exposition format for pull scrapers; `wang-otel` owns the
  counter/gauge/histogram and span model that would later ship to an OTLP
  collector.
- `wang-http` builds request/response text and matches segment routes only. It
  has no connection pool, timeout, retry, middleware chain, HTTP/2, streaming or
  TLS; actual I/O goes through the builtin `http` client/serve at the caller.
- `wang-url`, `wang-base64`, `wang-semver`, `wang-retry`, `wang-pool`,
  `wang-ringbuffer`, `wang-bloom`, `wang-validation`, `wang-log`,
  `wang-timeutil` and `wang-uuid` are pure in-process helpers: no network,
  persistence, background sweeper or cross-process coordination. The builtin
  `uuid.new()` / `uuid.v7()` is not a CSPRNG; `wang-uuid` validates and
  inspects shapes but does not add cryptographic randomness.
- `wang-bytemsg233` is a Wang-side runtime subset of the bytemsg233 Go wire
  format, not the official toolchain. It covers varint/zigzag/field header/
  length-delimited/fixed32/64 frames; packed/delta/bitset/string-list blocks,
  schema parsing and codegen are out of scope.
- `wang-qcp` implements only the QCP packet frame (header, SeqID/PathID/
  Priority, CRC32 IEEE) aligned to `qcp-lib-go`. UDP transport, ARQ/Fast NACK,
  0-RTT resume, anti-replay, connection migration, multi-path selection and
  control/dispatch frames are blocked; see `libraries/wang-qcp/README.md`.
- `datetime` does not embed the IANA time-zone database. It supports UTC and
  fixed offsets; DST and named zones are planned.
- `cron` implements five fields. Seconds, aliases such as `@daily`, and
  DST-aware scheduling are planned.
- `wang-cli` moved into the language as `import cli;`. The external
  `libraries/wang-cli` repository is a frozen mirror. The built-in package
  provides rendering primitives, not a raw-mode event loop like Bubble Tea's
  `Program`; keyboard/mouse input and alternate-screen lifecycle are planned.

