# Windows single-buffer editor verification

Base `ed8d32e257a2d99d327eceb491ea0293a27dfbd3`. The prior CLI exactly matched the supplied SHA-256 before the baseline check and after the new group.

## Baseline

The buffer consists of `// 🐾`, CRLF, then this line:

```wang
enum Motion { Idle(), Move(int32) } fn speed(m: Motion) -> int32 { return match (m) { Motion.Move(raw) if (raw > 0) => raw, _ => 0 }; } fn main() {}
```

`wang check main.wang` exited 0. With those exact UTF-8 bytes on stdin, both `wang editor --offset 105 --rename velocity` and `wang editor --offset 126 --rename velocity` returned 1 and `No resolved Wang symbol here`. Each process exited within five seconds. The fixture was removed.

## Candidate

```powershell
$env:WANG_P01_TYPED_ASYNC = $null
$env:CARGO_PROFILE_TEST_DEBUG = '0'
cargo test --locked --offline -j 2 -p wang-core --lib -- editor::tests:: --test-threads=1 --nocapture
openspec validate index-checked-named-match-bindings --strict
```

The compile and filtered test harness ran separately under 180 s and 25 s deadlines. **10 passed, 0 failed, 98 filtered**. All five owned baseline and candidate processes were waited on; none remained.

- All three cursor positions on one index resolve the same local with UTF-16 starts 105, 114, 126. Applying the returned edits in memory, reindexing, and checking the unchanged original confirms the rename boundaries.
- Repeated names in separate arms remain distinct, including interpolated result references. Literal text is not selected.
- A constructor argument stays a parameter use, the case stays a non-renamable variant and a discarded argument creates no declaration.
- A mismatched enum owner or importing buffer does not bind an unproved candidate to a same-name global. The six prior editor tests, including Option and Result, still pass.

Candidate evidence covers the shared in-process index, not freshly packaged IDE integrations, a multi-module index, or another platform. No Wang program or lifecycle hook ran.
