# Verification

Windows x64 on a detached f3a922e baseline before integration.

- Offline workspace check and native runtime rebuild passed.
- AOT Rust test harness reported 43 pass, zero fail. Two legacy optional
  `hello.obj` fixtures self-skipped because the files are not checked in.
  Actual Cranelift x86-64 musl ELF and x86-64 Darwin Mach-O relocatable objects
  each had real Wang code, relocations, and a hosted runtime symbol reference.
- Built and ran real Win64 PE32+ from a PATH without cl, cc, rustc, lld or link;
  rebuilt and ran the same source via WANG_AOT_CC=1 and the installed MSVC SDK.
  Both exited successfully, with stdout byte-identical to the VM.
- OpenSpec strict: 186 passed. No standalone Linux or Darwin executable run;
  Linux execution belongs to the exact combined Kiri gate, and Darwin
  execution requires a Darwin host.
