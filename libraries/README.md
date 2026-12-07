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

| Repository | Tag | Status | AOT | Purpose |
|---|---|---|---|---|
| `wang-redis` | `v0.2.0` | implemented | yes | RESP2 client for native Wang: strings, hashes, lists, keys, scan, pipeline; offline codec and live TCP path tested |
| `wang-mysql` | `v0.2.0-alpha.2` | partial | builder yes; wire no | SQL builders (join/group by/having, batch insert, upsert, placeholder binding) and protocol groundwork; wire client blocked on binary-safe bytes |
| `wang-cache` | `v0.2.0` | implemented | yes | In-process TTL cache with optional LRU capacity, peek and hit-rate counters |
| `wang-guava` | `v0.1.0` | implemented | yes | Guava-style strings, preconditions, collections, stopwatch, token-bucket limiter |
| `wang-dborm` | `v0.1.0-alpha.1` | partial | pool/builder yes; wire no | Connection pool, sessions, repository SQL builder; in-memory driver only |
| `wang-kafka` | `v0.1.0-alpha.1` | partial | yes (codec) | Kafka wire codec: big-endian/varint primitives, CRC32C, request frames, record batch v2, response decoding; no TCP client |
| `wang-jwt` | `v0.1.0` | implemented | yes | JWT HS256 signing, verification, claims helpers, base64url codec |
| `wang-id` | `v0.1.0` | implemented | yes | Snowflake IDs with injectable clock, rollback clamping, parse helpers, Base62 |
| `wang-csv` | `v0.1.0` | implemented | yes | RFC 4180 CSV parse/stringify with quoted fields, CRLF and BOM handling |
| `wang-mail` | `v0.1.0` | implemented | yes | MIME message builder and SMTP client commands over native TCP |
| `wang-prometheus` | `v0.1.0` | implemented | yes | Prometheus text-format registry: counters, gauges, histograms, labels |

Test totals: redis 6, mysql 7, cache 7, guava 6, dborm 6, kafka 10, jwt 5,
id 6, csv 7, mail 8, prometheus 6 — 74 external library tests. Built-in
package tests add datetime 7, cron 5 and cli 3. AOT smokes pass for every
external library and match the interpreter byte for byte. `wang-dborm` AOT
covers the pool, session and SQL builder, not a network driver.

`wang-kafka` is `partial` for one reason: `net.tcp_recv` returns a lossy UTF-8
`String`, so a real broker connection would corrupt binary record batches. The
codec is complete and tested against captured frame layouts; a client lands only
after Wang grows a binary-safe `bytes` value or a hex transport.

The GitHub remotes listed above are live and track `main`; each repository's
tag matches the table. A consumer can pin either a tag or a commit, or use a
local `path` while developing.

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
