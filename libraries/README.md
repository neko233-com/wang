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
| datetime | `import datetime;` | `crates/wang-core/stdlib/datetime.wang` | `crates/wang-core/stdlib/tests/datetime.wang` | implemented; interpreter/AOT/Wasm |
| cron | `import cron;` | `crates/wang-core/stdlib/cron.wang` | `crates/wang-core/stdlib/tests/cron.wang` | implemented; interpreter/AOT/Wasm |
| cli | `import cli;` | `crates/wang-core/stdlib/cli.wang` | `crates/wang-core/stdlib/tests/cli.wang` | implemented; interpreter/AOT/Wasm |

Built-in packages are registered in `crates/wang-core/src/builtin_packages.rs`.
They are not listed in the external catalog and are not cloned by
`scripts/sync-libraries.*`. The old `libraries/wang-datetime`,
`libraries/wang-cron` and `libraries/wang-cli` directories are frozen historical
mirrors; do not add new features there.

Docs: [`docs/datetime.md`](../docs/datetime.md),
[`docs/cron.md`](../docs/cron.md), [`docs/cli.md`](../docs/cli.md).

## External library catalog

These are **independent Git repositories**, not submodules. The parent Wang
repository only tracks this catalog and the sync scripts. Each child directory
owns its own `.git`, tags, release cadence, and issues.

Why not submodules: a game project may pin `wang-redis@v0.1.0` while another team
tracks `main`; submodules make that awkward. `wang.toml` already supports public
Git tags (and local paths), so each library is consumed like a Go module.

Entries marked `local-only` have no reachable GitHub remote yet: there is no published tag, and the current version lives in that library's own `wang.toml`.

| Repository | Tag | Status | AOT | Purpose |
|---|---|---|---|---|
| `wang-redis` | `v0.1.0` | implemented | yes | RESP2 client for native Wang: strings, hashes, lists, keys, scan, pipeline; offline codec and live TCP path tested |
| `wang-pg` | local-only | partial | yes | PostgreSQL wire client: startup, SCRAM-SHA-256, simple-query text results; no TLS or extended protocol |
| `wang-mysql` | `v0.1.0-alpha.1` | partial | yes | MySQL wire client: handshake, native / caching_sha2 fast auth, COM_QUERY text results; plus SQL builders |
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

Test totals: existing external 97 (redis 6, pg 5, mysql 9, cache 7, guava 6,
orm 7, kafka 10, jwt 5, id 6, csv 7, mail 8, prometheus 6, bytemsg233 11, qcp 4)
plus 57 new offline utilities (url 5, base64 5, semver 5, retry 4, pool 3,
ringbuffer 4, bloom 3, validation 5, log 4, otel 5, timeutil 4, uuid 4, http 6).
Built-in package tests add datetime 7, cron 5 and cli 3. AOT smokes pass for the
sampled external libraries and match the interpreter byte for byte. `wang-orm`
AOT covers metadata, DDL, CRUD SQL and the memory session, not a live database.

`wang-bytemsg233` and `wang-qcp` are Wang-side runtime subsets of third-party Go
repositories (`neko233-com/bytemsg233`, `neko233-com/qcp`). They are not the
official Go toolchains or SDKs, and their remotes have not been pushed yet;
they ship from this checkout until an authorized release.

`wang-kafka` is `partial` because only the codec exists. Binary-safe transport is
now available as `net.tcp_send_hex` / `net.tcp_recv_hex` (used by wang-pg and
wang-mysql), so a broker client is implementation work rather than a language
blocker; SASL and TLS are still missing.

Remotes that are live track `main`. Libraries marked local-only exist in this
checkout with no reachable GitHub remote yet; push requires explicit
authorization. A consumer can pin either a tag or a commit, or use a local
`path` while developing.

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
- Tests live under `tests/` and must be runnable with `wang test tests/<file>.wang -j 4`.
- Never import a sibling library through a relative path in production code.
  Use a declared Git/path dependency so the repo stays independently cloneable.
- A library that cannot work yet must say `partial` or `planned` in its README
  and in this catalog. No silent success.
- A capability that every Wang project needs belongs in `crates/wang-core/stdlib/`
  as a built-in package, not in an external repository.

