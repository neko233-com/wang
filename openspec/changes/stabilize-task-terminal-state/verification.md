# Verification

Windows x64:
- Reproduced the late-token/cancel case on the prior executable: both VM and Cranelift returned exit 1.
- Rebuilt the MSVC object and the CLI. The four terminal-state cases, including multiple joiners, passed on VM and self-linked Cranelift (zero unsupported).
- The existing task lifecycle example passed on both backends. CLI M:N exit-drain regression passed.
- OpenSpec validated strictly; cross-platform CI remains required.
