# Verification

The old Windows CLI accepted both a malformed and an unsupported package
lock. The new CLI/core rejects both and never rewrites them via get/update.
Thirty Rust integration tests passed (parse cache, module policy and hot
transactions); strict OpenSpec validation passed.

A fresh two-module Windows watcher printed the old dependency value 1. Adding
an unsupported lock was detected and reported, while the old VM continued to
run; editing the dependency still did not install it. Repairing the lock in
place triggered a rebuild, printed 9 in the same process and exited 0.
