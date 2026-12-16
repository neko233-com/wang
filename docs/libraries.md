# Official libraries

Wang delivers official capability through two channels.

**Implementation policy:** Built-in libraries must be implemented in Wang, not as thin wrappers over a host-language library. Official second-party libraries and new tools are written in Wang as well. Rust provides the production compiler, runtime and minimal host primitives; Linux targets static musl. See the [long-term architecture decision](implementation-policy.md).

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
| [soa](soa.md) | `import soa;` | `crates/wang-core/stdlib/soa.wang` | `crates/wang-core/stdlib/tests/soa.test.wang` | int32 columns, VM + native; Wasm not verified |
| `bigint` | `import bigint;` | `crates/wang-core/stdlib/bigint.wang` | `crates/wang-core/stdlib/tests/bigint.test.wang` | partial (written, not run) |
| `decimal` | `import decimal;` | `crates/wang-core/stdlib/decimal.wang` | `crates/wang-core/stdlib/tests/decimal.test.wang` | partial (written, not run) |
| `yamlconfig` | `import yamlconfig;` | `crates/wang-core/stdlib/yamlconfig.wang` | `crates/wang-core/stdlib/tests/yamlconfig.test.wang` | partial (written, not run) |
| `flags` | `import flags;` | `crates/wang-core/stdlib/flags.wang` | `crates/wang-core/stdlib/tests/flags.test.wang` | partial (written, not run) |
| `heap` | `import heap;` | `crates/wang-core/stdlib/heap.wang` | `crates/wang-core/stdlib/tests/heap.test.wang` | partial (written, not run) |
| `timer` | `import timer;` | `crates/wang-core/stdlib/timer.wang` | `crates/wang-core/stdlib/tests/timer.test.wang` | partial (written, not run) |
| `csvstream` | `import csvstream;` | `crates/wang-core/stdlib/csvstream.wang` | `crates/wang-core/stdlib/tests/csvstream.test.wang` | partial (written, not run) |
| `utf8` | `import utf8;` | `crates/wang-core/stdlib/utf8.wang` | `crates/wang-core/stdlib/tests/utf8.test.wang` | partial (written, not run) |
| `uri` | `import uri;` | `crates/wang-core/stdlib/uri.wang` | `crates/wang-core/stdlib/tests/uri.test.wang` | partial (written, not run) |
| `binary` | `import binary;` | `crates/wang-core/stdlib/binary.wang` | `crates/wang-core/stdlib/tests/binary.test.wang` | partial (extensions pending) |
| `framing` | `import framing;` | `crates/wang-core/stdlib/framing.wang` | `crates/wang-core/stdlib/tests/framing.test.wang` | partial (written, not run) |
| `baseenc` | `import baseenc;` | `crates/wang-core/stdlib/baseenc.wang` | `crates/wang-core/stdlib/tests/baseenc.test.wang` | partial (written, not run) |
| `checksum` | `import checksum;` | `crates/wang-core/stdlib/checksum.wang` | `crates/wang-core/stdlib/tests/checksum.test.wang` | partial (written, not run) |
| [png](png.md) | `import png;` | `crates/wang-core/stdlib/png.wang` | `crates/wang-core/stdlib/tests/png.test.wang` | RGBA8 export only; Windows x64 VM, archive and native verified |
| [minstd](minstd.md) | `import minstd;` | `crates/wang-core/stdlib/minstd.wang` | `crates/wang-core/stdlib/tests/minstd.test.wang` | non-secure replay; Windows x64 VM, archive and native verified |
| [hit2d](hit2d.md) | `import hit2d;` | `crates/wang-core/stdlib/hit2d.wang` | `crates/wang-core/stdlib/tests/hit2d.test.wang` | integer geometry; Windows x64 VM, archive and native verified |
| [wav](wav.md) | `import wav;` | `crates/wang-core/stdlib/wav.wang` | `crates/wang-core/stdlib/tests/wav.test.wang` | PCM16 inspection and export; Windows x64 VM, archive and native verified |
| `datetime` | `import datetime;` | `crates/wang-core/stdlib/datetime.wang` | `crates/wang-core/stdlib/tests/datetime.test.wang` | implemented |
| `cron` | `import cron;` | `crates/wang-core/stdlib/cron.wang` | `crates/wang-core/stdlib/tests/cron.test.wang` | implemented |
| `cli` | `import cli;` | `crates/wang-core/stdlib/cli.wang` | `crates/wang-core/stdlib/tests/cli.test.wang` | implemented |
| `stopwatch` | `import stopwatch;` | `crates/wang-core/stdlib/stopwatch.wang` | `crates/wang-core/stdlib/tests/stopwatch.test.wang` | implemented |
| `fs` | `import fs;` | `crates/wang-core/stdlib/fs.wang` | `crates/wang-core/stdlib/tests/fs.test.wang` | partial |
| `io` | `import io;` | `crates/wang-core/stdlib/io.wang` | `crates/wang-core/stdlib/tests/io.test.wang` | partial |
| `os` | `import os;` | `crates/wang-core/stdlib/os.wang` | `crates/wang-core/stdlib/tests/os.test.wang` | partial |
| `sync` | `import sync;` | `crates/wang-core/stdlib/sync.wang` | `crates/wang-core/stdlib/tests/sync.test.wang` | partial |
| `server` | `import server;` | `crates/wang-core/stdlib/server.wang` | `crates/wang-core/stdlib/tests/server.test.wang` | partial |

The built-in packages share the workspace version. Historical VM and Windows x64 Cranelift results cover older suites, not the new bigint, decimal, yamlconfig, flags, heap, timer, csvstream, utf8, uri, framing, baseenc and checksum packages, the changes to binary and server or the current candidate. In `libraries.json`, a false backend flag is not a passing result; it may indicate a pending check. Wasm is experimental. External libraries require independent verification.

```wang
import datetime;
import cron;
import cli;

fn main() {
    let now = datetime.now();
    Io.Println(now.format("yyyy-MM-dd HH:mm:ss"));
    Io.Println(cron.next("*/15 * * * *", now.to_epoch_ms()));
    Io.Println(cli.bold("wang"));
}
```

The registry is `crates/wang-core/src/builtin_packages.rs`. For `import name;`, the project policy is checked against the declared package name before choosing the embedded source or a declared dependency. Use a quoted path for a local file. Explicit archive links resolve the bundled package source, not the current compiler's version.

Details: [baseenc](./baseenc.md), [checksum](./checksum.md), [framing](./framing.md), [binary](./binary.md), [server](./server.md), [utf8](./utf8.md), [uri](./uri.md), [csvstream](./csvstream.md), [heap](./heap.md), [timer](./timer.md), [flags](./flags.md), [yamlconfig](./yamlconfig.md), [decimal](./decimal.md), [bigint](./bigint.md), [`datetime.md`](./datetime.md), [`cron.md`](./cron.md), [`cli.md`](./cli.md).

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

This table is a catalog, not a test report. A `local-only` entry may be absent from a checkout. See the verification section for current working-copy evidence; tags do not include unpublished edits.

| Repository | Tag | Status | Interpreter | AOT | Purpose |
|---|---|---|---|---|---|
| `wang-redis` | `v0.1.0` | implemented | yes | yes | RESP2 client over TCP: strings, hashes, lists, keys, scan, pipeline, offline RESP codec |
| `wang-cache` | `v0.1.0` | implemented | yes | yes | In-process TTL cache with optional LRU capacity |
| `wang-guava` | `v0.1.0` | implemented | yes | yes | Guava-style strings, preconditions, collections, stopwatch, token-bucket limiter |
| `wang-orm` | local-only | partial | yes (DDL/CRUD/memory) | yes (DDL/CRUD/memory) | Metadata-driven ORM: entity metadata, DDL, add-only migrations, CRUD SQL, sessions over pg/mysql, raw SQL; no relations or lazy loading |
| `wang-pg` | local-only | partial | yes | yes | PostgreSQL wire client: startup, SCRAM-SHA-256, simple query text results; no TLS or extended protocol |
| `wang-mysql` | `v0.1.0-alpha.1` | partial | partial | partial | Local checkout: SQL builders, MySQL text and prepared queries, transactions; no TLS or full SHA-2 authentication |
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
    Io.Println(cli.bold("wang"));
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
wang task native-libraries
wang task aot-libraries
```

All three external gates read the same 27-entry catalog. Each reports every
absent checkout and continues with the rest, then fails if any entry was
missing or failed. The VM and native suites require actual passing tests.
For parallel worktrees, `scripts/verify-libraries.ps1 -LibraryRoot <checkout-directory>` can point at the existing independent library checkouts without changing the catalog.
The default Cranelift build gate builds each smoke program in a fresh directory, locates
the generated executable rather than assuming its name, and compares its
stdout byte for byte with the VM. Prefer hex for protocol frames and explicit
JSON scalar extraction when printing smoke output.

Source provenance is separate from these test gates. Before the grouped Windows
verification, run the read-only `scripts/preflight_library_inputs.py`
(Python 3.11+, `-I -B`) with an absolute trusted Git executable (`--git`),
a separately approved local checkout root (`--root`), an independently
reviewed JSON pin manifest (`--pins`), and its reviewed digest (`--sha256`).
The script header documents the manifest format. The preflight does not run
tests, sync checkouts, or verify a tag. Only 27 exact source matches admit
the full catalog; a subset, including the four public controls, does not.
VM/native/AOT, consumer integration, and offline dependency restoration
remain separate gates.

Historical local working-tree evidence from 2026-12-13 (not current verification or tags):

| Library | Strict tests, each of VM and native on Windows x64 and Linux x86_64 |
|---|---:|
| wang-redis | 6 |
| wang-mysql | 8 |
| wang-cache | 9 |
| wang-guava | 6 |

All three full Windows gates exit nonzero: 4 passed, 23 missing, 0 failed
among present repositories. This includes a missing wang-kafka checkout.
The 29 tests above are included in the root suite when those libraries are
present, not extra cases to be added to it. When the corresponding platform phase is authorized, recheck these four with the current VM and Cranelift:

```powershell
$only = 'wang-redis,wang-mysql,wang-cache,wang-guava'
foreach ($mode in 'vm','native','aot') {
    pwsh -NoProfile -File ./scripts/verify-libraries.ps1 -Mode $mode -Only $only
    if ($LASTEXITCODE) { throw "Library verification failed: $mode" }
}
pwsh -NoProfile -File ./libraries/wang-redis/tests/reject.ps1 -Wang ./target/debug/wang.exe
```

Redis 7.4.12 was separately exercised in a disposable Kiri Linux x86_64
container without host port mappings (`--network none`, loopback only).
The historical VM and static musl native executable both ran
`wang-redis/tests/live.wang`: a multi-read UTF-8 value with CRLF, SCAN,
null, hash, list, a five-command pipeline, connection reuse and cleanup.
Nine malformed RESP inputs were rejected by both VM and native on both
platforms. Neither this test nor SQL output proves MySQL or Kafka connectivity.

A separate isolated MySQL 8.4.13 service ran `wang-mysql/tests/live.wang`
on Linux x86_64 (VM and static native).
This exercised temporary InnoDB tables, bound parameters, text and binary
rows, NULL vs empty, transaction rollback, 300 rows with sequence rollover,
error recovery and plugin switching. A disposable account with a server-generated
nonempty credential also passed native-password authentication in the recorded VM and native paths.
The historical Windows VM and native mock suites each covered a split response and nine
rejections. These are working-tree results, **not** features verified at the tag.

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
- `wang-mysql` uses synchronous plain TCP. No TLS, RSA full authentication, pooling, multi-results, LOCAL INFILE or multi-packet messages. Do not use it on untrusted networks.
- `wang-orm` is metadata-driven, not annotation-driven: Wang has no source-level
  attribute reflection, so entities are declared with a builder. It generates
  DDL/CRUD SQL and runs it through `wang-pg`/`wang-mysql`, but has no relations,
  lazy loading, dirty checking, identity map or cascades. `sync` is add-only.
- `wang-redis` covers the RESP2 commands used by the library (strings, hashes,
  lists, keys, scan, pipeline). RESP3, cluster, Sentinel, transactions, Lua,
  Pub/Sub receive loops, connection pools, and binary-safe values are planned.
  Keys are encoded as raw strings, so untrusted keys must be validated.
- `wang-cache` is in-process only: no cross-process locking, no persistence, no
  background sweeper. Expiry is lazy. Use `has` to distinguish empty strings from missing keys. Bounded caches purge expired entries before LRU eviction; `peek` does not affect recency.
- `wang-kafka` is catalogued as a codec, not a tested broker client. It is not present in this checkout. Wang has binary-safe TCP byte and hex transport; no broker test was performed.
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
  `Uuid.New()` / `Uuid.V7()` is not a CSPRNG; `wang-uuid` validates and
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

