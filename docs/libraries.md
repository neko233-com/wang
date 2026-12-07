# Official libraries

Wang delivers official capability through two channels.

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

| Repository | Tag | Status | Interpreter | AOT | Purpose |
|---|---|---|---|---|---|
| `wang-redis` | `v0.1.0` | implemented | yes | yes | RESP2 client over TCP, offline RESP codec |
| `wang-cache` | `v0.1.0` | implemented | yes | yes | In-process TTL cache |
| `wang-guava` | `v0.1.0` | implemented | yes | yes | Guava-style strings, preconditions, collections, stopwatch, token-bucket limiter |
| `wang-dborm` | `v0.1.0-alpha.1` | partial | yes (pool/builders) | yes (pool/builders) | Connection pool, sessions, repository SQL builder; in-memory driver until a binary-safe wire lands |
| `wang-mysql` | `v0.1.0-alpha.1` | partial | yes (builders) | no (wire) | SQL builders and protocol groundwork; wire client waits for binary-safe transport |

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

Each child directory is a normal Git repository with its own `origin`. The five
external repositories are published on GitHub with `main` and version tags;
consumers can pin a tag, a commit, or a local `path`. A missing remote still
produces a warning and leaves local work intact.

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

`test-builtin` runs datetime 7, cron 5 and cli 3 tests. `test-libraries` runs
the 21 external library tests. `aot-libraries` builds and runs the AOT smoke for
the built-in packages plus all five external repositories; the MySQL and DBORM
smokes cover builders only, not a network connection.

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
- `wang-dborm` has no network driver. `Connection.execute` records SQL in
  memory; the pool/session/repository contract is stable, but do not claim a
  usable MySQL/Postgres ORM until a binary-safe wire client passes loopback
  AOT tests.
- `wang-mysql` has no wire client yet. MySQL's handshake and result packets are
  binary; `net.tcp_recv` returns a lossy UTF-8 `String`, so a correct client
  needs a binary-safe `bytes` type or a native host extension.
- `wang-redis` covers RESP2 commands used by the library; RESP3, cluster,
  Sentinel, transactions, Lua, connection pools, and binary-safe values are
  planned.
- `datetime` does not embed the IANA time-zone database. It supports UTC and
  fixed offsets; DST and named zones are planned.
- `cron` implements five fields. Seconds, aliases such as `@daily`, and
  DST-aware scheduling are planned.
- `wang-cli` moved into the language as `import cli;`. The external
  `libraries/wang-cli` repository is a frozen mirror. The built-in package
  provides rendering primitives, not a raw-mode event loop like Bubble Tea's
  `Program`; keyboard/mouse input and alternate-screen lifecycle are planned.
