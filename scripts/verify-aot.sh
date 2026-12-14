#!/usr/bin/env bash
# Existing release workflow delegates to the same VM/Cranelift comparison as CI.
set -euo pipefail
exec pwsh -NoProfile -File "$(dirname "$0")/verify-aot.ps1" -Wang "${1:-./target/release/wang}"
