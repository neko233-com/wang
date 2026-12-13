# Wang language registrations

These optional Git submodules pin the exact revisions used for external
contributions. They are **not** Wang libraries, editor distribution inputs,
compiler dependencies, or proof of acceptance by upstream maintainers.
The [website](https://wang.neko233.com/), [documentation](https://wang.neko233.com/docs/)
and [reference](../docs/language-reference.md) are the primary project links.

| Submodule | Maintenance scope | Public record |
| --- | --- | --- |
| [tree-sitter-wang](https://github.com/neko233-com/tree-sitter-wang) | Experimental grammar, generated parser, corpus, highlight/fold/tag queries | Project-maintained, not bundled by GitHub or editors |
| [wang-highlighters](https://github.com/neko233-com/wang-highlighters) | Experimental Highlight.js, Prism, Shiki, Pygments, Rouge and Sublime Text adapters | Opt-in; TextMate comes from [wang-vscode](../editors/vscode/) |
| [pldb](https://github.com/neko233-com/pldb/tree/codex/add-wang) | Fork: `concepts/wang.scroll` | [PLDB #706](https://github.com/breck7/pldb/pull/706) |
| [chroma](https://github.com/neko233-com/chroma/tree/codex/add-wang) | Fork: lexer XML, generated index and fixtures | [Chroma #1636](https://github.com/alecthomas/chroma/pull/1636) |
| [highlight.js](https://github.com/neko233-com/highlight.js/tree/codex/add-wang) | Fork: third-party listing only; the grammar lives in wang-highlighters | [Highlight.js #4652](https://github.com/highlightjs/highlight.js/pull/4652) |

Requests without a maintained fork: [Compiler Explorer #10107](https://github.com/compiler-explorer/compiler-explorer/issues/10107)
and [WinGet #505418](https://github.com/microsoft/winget-pkgs/issues/505418).
Follow the upstream links for live status. A request is not an integration.
For release-specific examples and binary versions use the corresponding
[release tag](https://github.com/neko233-com/wang/releases), not the version on main.

## Maintenance (PowerShell 7, from the Wang root)

```powershell
git submodule update --init -- registrations
git submodule status -- registrations
```

For just one integration, use its path instead of `registrations`. The large
forks default to shallow checkout. Routine checkout pins commits, not branch tips.
To build editor packages without fetching registration forks, initialize only
`editors` with `git submodule update --init --recursive -- editors`.

1. Inspect the submodule's pinned revision, its upstream contribution rules and
   the branch in `.gitmodules`. Create or switch to the intended branch before editing.
   Do not develop on a detached HEAD. Check for local changes first.
2. Keep source and fixtures together in the child repository. Follow its README
   for generation and checks. For Chroma regenerate lexer metadata and review the token
   fixture for error tokens; for Tree-sitter review generated C and the corpus.
3. Push the child commit first when authorized. Keep pinned commits reachable,
   including after an upstream PR is merged. Never delete a fork branch that is
   still the only published reference to a pinned commit.
4. Stage just the changed gitlink in Wang and review the pointer, for example:

```powershell
git add -- registrations/tree-sitter-wang
git diff --cached --submodule=short -- registrations/tree-sitter-wang
```

Do not vendor the child sources. This directory is separate from the four
editor integrations and from independent official libraries in `libraries/`.
