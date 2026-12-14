# Wang official libraries

Wang has two delivery channels for official capability:

1. **Built-in packages** embedded in the compiler and VM. `import datetime;`,
   `import cron;` and `import cli;` work in any project with no `wang.toml`
   dependency, and the same source runs in the interpreter, native AOT, Wasm, and
   `.wanglib`.
2. **External libraries** as independent Git repositories. These are optional,
   versioned with tags, and consumed like Go modules.

## Built-in packages

| Package | Import | Source | Tests | Status |
|---|---|---|---|---|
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
| [png](../docs/png.md) | `import png;` | `crates/wang-core/stdlib/png.wang` | `crates/wang-core/stdlib/tests/png.test.wang` | RGBA8 export only; Windows x64 VM, archive and native verified |
| [minstd](../docs/minstd.md) | `import minstd;` | `crates/wang-core/stdlib/minstd.wang` | `crates/wang-core/stdlib/tests/minstd.test.wang` | non-secure replay; Windows x64 VM, archive and native verified |
| [hit2d](../docs/hit2d.md) | `import hit2d;` | `crates/wang-core/stdlib/hit2d.wang` | `crates/wang-core/stdlib/tests/hit2d.test.wang` | integer geometry; Windows x64 VM, archive and native verified |
| [wav](../docs/wav.md) | `import wav;` | `crates/wang-core/stdlib/wav.wang` | `crates/wang-core/stdlib/tests/wav.test.wang` | PCM16 inspection and export; Windows x64 VM, archive and native verified |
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

Built-in packages are registered in `crates/wang-core/src/builtin_packages.rs`.
They are not listed in the external catalog and are not cloned by
`scripts/sync-libraries.*`. The old `libraries/wang-datetime`,
`libraries/wang-cron` and `libraries/wang-cli` directories are frozen historical
mirrors; do not add new features there.

Docs: [baseenc](../docs/baseenc.md), [checksum](../docs/checksum.md), [framing](../docs/framing.md), [binary](../docs/binary.md), [server](../docs/server.md), [utf8](../docs/utf8.md), [uri](../docs/uri.md), [csvstream](../docs/csvstream.md), [heap](../docs/heap.md), [timer](../docs/timer.md), [flags](../docs/flags.md), [yamlconfig](../docs/yamlconfig.md), [decimal](../docs/decimal.md), [bigint](../docs/bigint.md), [`docs/datetime.md`](../docs/datetime.md),
[`docs/cron.md`](../docs/cron.md), [`docs/cli.md`](../docs/cli.md).

## External library catalog

These are **independent Git repositories**, not submodules. The parent Wang
repository only tracks this catalog and the sync scripts. Each child directory
owns its own `.git`, tags, release cadence, and issues.

Why not submodules: a game project may pin `wang-redis@v0.1.0` while another team
tracks `main`; submodules make that awkward. `wang.toml` already supports public
Git tags (and local paths), so each library is consumed like a Go module.

Catalog entries do not imply local availability or current verification. Historical tags do not contain local edits.

| Repository | Tag | Status | AOT | Purpose |
|---|---|---|---|---|
| `wang-redis` | `v0.1.0` | implemented | yes | RESP2 client for native Wang: strings, hashes, lists, keys, scan, pipeline; offline codec and live TCP path tested |
| `wang-pg` | local-only | partial | yes | PostgreSQL wire client: startup, SCRAM-SHA-256, simple-query text results; no TLS or extended protocol |
| `wang-mysql` | `v0.1.0-alpha.1` | partial | partial | Local checkout: SQL builders, MySQL text and prepared queries, transactions; no TLS or full SHA-2 authentication |
| `wang-cache` | `v0.1.0` | implemented | yes | In-process TTL cache with optional LRU capacity, peek and hit-rate counters |
| `wang-guava` | `v0.1.0` | implemented | yes | Guava-style strings, preconditions, collections, stopwatch, token-bucket limiter |
| `wang-orm` | local-only | partial | yes | Metadata ORM: entity metadata, DDL, add-only migrations, CRUD SQL, sessions over pg/mysql, raw SQL |
| `wang-kafka` | local-only | partial | yes (codec) | Kafka wire codec: big-endian/varint primitives, CRC32C, request frames, record batch v2, response decoding; no TCP client |
| `wang-jwt` | local-only | implemented | yes | JWT HS256 signing, verification, claims helpers, base64url codec |
| `wang-id` | local-only | implemented | yes | Snowflake IDs with injectable clock, rollback clamping, parse helpers, Base62 |
| `wang-csv` | local-only | implemented | yes | RFC 4180 CSV parse/stringify with quoted fields, CRLF and BOM handling |
| `wang-mail` | local-only | implemented | yes | MIME message builder and SMTP client commands over native TCP |
| `wang-prometheus` | local-only | implemented | yes | Prometheus text-format registry: counters, gauges, histograms, labels |
| `wang-bytemsg233` | local-only | partial | yes | bytemsg233 wire subset: varint, zigzag, field header, length-delimited strings/bytes, fixed32/64; no schema compiler or codegen |
| `wang-qcp` | local-only | partial | yes | QCP packet frame codec aligned to qcp-lib-go, CRC32 IEEE; UDP transport, ARQ, session and multi-path blocked |
| `wang-url` | local-only | implemented | yes | URL parse/build, percent escape/unescape and query encoding/decoding |
| `wang-base64` | local-only | implemented | yes | Standard and URL-safe Base64 codec with shape validation |
| `wang-semver` | local-only | implemented | yes | Semantic version parse, compare and validity check |
| `wang-retry` | local-only | implemented | yes | Exponential/linear backoff planning with optional jitter; does not sleep |
| `wang-pool` | local-only | implemented | yes | Generic idle/leased object pool with FIFO handout and accounting |
| `wang-ringbuffer` | local-only | implemented | yes | Fixed-capacity overwrite ring buffer, FIFO pop/peek |
| `wang-bloom` | local-only | implemented | yes | Bloom filter, configurable capacity and false-positive rate |
| `wang-validation` | local-only | implemented | yes | Email/URL/phone/numeric/range validators and result records |
| `wang-log` | local-only | implemented | yes | In-memory structured logger, levels, derived fields and formatters |
| `wang-otel` | local-only | partial | yes | OTEL metrics (counter/gauge/histogram) and spans, OTLP-ish JSON; OTLP network export blocked |
| `wang-timeutil` | local-only | implemented | yes | Duration parse/format, leap-year and days-in-month helpers |
| `wang-uuid` | local-only | implemented | yes | UUID validation, version/variant inspection and generator wrappers |
| `wang-http` | local-only | partial | yes | Request/response builders, segment router and descriptors; no live socket |

### Verification

Historical snapshot, 2026-12-13: four worktrees present. The C++ exporter used in this snapshot is retired; current smoke uses Cranelift. Strict VM and native tests on Windows x64
and Linux x86_64: Redis 6, MySQL 8 offline tests, cache 9, Guava 6. Each Windows
wang2cpp smoke matched its VM output. Redis 7.4.12 and MySQL 8.4.13 were also exercised on Linux
in all three modes. The other 23 entries are missing here, including Kafka;
their catalog descriptions are not verification. All complete catalog gates
therefore exit nonzero. [Reproduction and boundaries](../docs/libraries.md#verification).

`local-only` means there is no published tag in this catalog. A separate
checkout is required. Do not create an empty repository to satisfy a gate.

## Sync

```powershell
# Clone missing repositories, leave existing worktrees untouched.
.\scripts\sync-libraries.ps1

# Fetch and fast-forward existing repositories.
.\scripts\sync-libraries.ps1 -Pull
```

```bash
./scripts/sync-libraries.sh
./scripts/sync-libraries.sh --pull
```

The remotes are `github.com/neko233-com/<name>`. If a remote does not exist yet,
the script warns and leaves the local repository intact; use `-Strict` to fail.

## Using an external library

A consuming project declares a public Git tag, exactly like Go:

```toml
[dependencies]
redis = { git = "https://github.com/neko233-com/wang-redis", tag = "v0.1.0" }
```

```wang
import cli;
import redis;

fn main() {
    io.println(cli.bold("wang"));
}
```

For local development use a path dependency instead:

```toml
[dependencies]
redis = { path = "../libraries/wang-redis" }
```

## Rules for library repos

- Each repository has its own `wang.toml` with `entry = "src/lib.wang"`.
- Tests use `tests/*.test.wang` and must be runnable with `wang test tests --strict -j 4`.
- Never import a sibling library through a relative path in production code.
  Use a declared Git/path dependency so the repo stays independently cloneable.
- A library that cannot work yet must say `partial` or `planned` in its README
  and in this catalog. No silent success.
- A capability that every Wang project needs belongs in `crates/wang-core/stdlib/`
  as a built-in package, not in an external repository.

