## Context

The archive opener returns a string on failure. After opening, VM load and
run return diagnostics. Flattening those diagnostics to text, then parsing
them back, would lose the archive-relative location and trace.

## Goals / Non-Goals

The explicit JSON mode reports actual errors and preserves normal exit
statuses. It does not classify arbitrary messages as panics, add a diagnostic
format, re-encode program stderr, or change the permission semantics of a
package. It does not promise cleanup after process termination.

## Decisions

1. Keep the existing archive-extension dispatch. Intercept only explicit
   JSON without watch before entering the text/archive watcher path.
2. Use the same `wanglib::open` interpreter consumer. It already checks ABI,
   target and package requirements. Wrap its string once without a fabricated
   location. Do not substitute project discovery or reparse a rendered message.
3. Pass arguments through the same host and hand the checked program to
   `Vm::load(..., false)`. Preserve both initialization and entry diagnostics.
   Finish the closure before process exit so its local VM leaves scope.
4. Share only the terminal JSONL presentation with the existing source run.
   Do not add a banner, summary, source query schema, or error for normal
   nonzero returns. The old text route still owns the installation notice.

## Risks / Trade-offs

An existing parser that ignored the explicit JSON request and scraped the
banner must use text mode. The opener can include multi-line text; JSON string
escaping preserves it inside a single record. The archive may have synthetic
module paths. A caller must not treat them as host filesystem authority.
