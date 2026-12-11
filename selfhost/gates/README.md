# selfhost acceptance gates

All gates are local PowerShell; no `crates/` edits, no git writes.
Run from the Wang repo root with `target/debug/wang.exe` present.

```powershell
$w = ".\target\debug\wang.exe"

powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\gates\zero_gc.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\gates\prune_modules.ps1"
powershell -NoProfile -ExecutionPolicy Bypass -File ".\selfhost\gates\collector_logging.ps1"
```

| Gate | Script | What it proves | Status (2026-12-11) |
|---|---|---|---|
| 0-GC / no global var | `zero_gc.ps1` | No top-level `var`/`let` in `selfhost/*.wang`; check + both test suites green; AOT build of the interpreter; native x3 + interpreter stdout agree on 6 goldens | PASS |
| Reachability prune | `prune_modules.ps1` | Referenced module kept (2 modules), pruned/unreferenced absent (1 module), reference to pruned module is a compile error, `--profile` denial gives `E_MODULE_DENIED` | PASS; symbol-level artifact proof **未验证** |
| Collector split / logging | `collector_logging.ps1` | Legacy collector symbols absent; Rc + weak-slot model; `gc.wang` runs; log suite green on interpreter and native | PASS for current state; long-term ownership/arena + structured-field key order **未验证** |

`collector_logging.md` in this directory records the read-only source survey
and the exact gaps. `docs/selfhost.md` records the language subset boundary
and the full command/result matrix.