# Focused Windows build input preflight

On the local development computer, run this before admitting a focused Cargo build:

```powershell
python -B scripts/preflight_focused_build.py --root <clean-worktree> <candidate.json>
```

It needs Python 3.11+ and Git. Put the manifest outside the candidate worktree. The companion reads the clean checkout and its runtime inputs; it does not run Cargo, launch Wang or tests, copy assets, or write a receipt. A nonzero exit stops admission. A pass means the static inputs match, not that the build was authorized, run, or successful.

Use schema `wang-focused-preflight/1` with these JSON fields:

| Field | Contents |
| --- | --- |
| `head`, `tree` | Exact lowercase `git rev-parse HEAD` and `git rev-parse 'HEAD^{tree}'` from the candidate. |
| `files` | Object mapping tracked repository-relative paths to SHA-256 of the candidate **worktree bytes**, including `Cargo.toml`, `Cargo.lock`, role package manifests, sources and declared dependency paths. |
| `roles` | Array of target records using the fields below. |
| `assets` | Exactly the four paths `crates/wang-aot/assets/runtime-{fs,types,sync,log}-x64-windows.obj`, each with its independently qualified raw SHA-256. The three local ignored objects must already exist. The command lists any missing assets without populating them. |

A sample selected role (pin each named file in `files`):

```json
{
  "id": "core_scoped_window",
  "manifest": "crates/wang-core/Cargo.toml",
  "kind": "test",
  "name": "scoped_window_match",
  "source": "crates/wang-core/tests/scoped_window_match.rs",
  "profile_test": true,
  "disposition": "selected",
  "dep_edges": [
    "crates/wang-core/tests/scoped_window_match.rs",
    "tests/f2-scoped-window-match.test.wang"
  ]
}
```

Identity is **package manifest + kind + target name**; the resolved source must also match. Two packages can use the same target name. For example, Core's `scoped_window_match` can be selected while the CLI package's `scoped_window_match` is compilation-only. If the manifest requests normal stock `wang` (`kind: bin`, `profile_test: false`, `disposition: stock`), also declare the one CLI integration target that triggers its production (`compile_only_trigger`). Neither of these roles is a selected Rust harness. If no normal executable is needed, omit both.

This resolver covers the checked-in Wang package conventions; it is not a general Cargo resolver and refuses ambiguous or feature-dependent targets. The declared edges are input pins, not dep-info or artifact evidence. Keep the real Cargo event, fresh original direct `.d`, complete embedded payload checks, qualified asset provenance and job termination checks in the actual build gate.
