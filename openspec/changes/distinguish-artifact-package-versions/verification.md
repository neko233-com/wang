# Verification

Windows x64 with the existing MSVC toolchain: six archive checks passed,
including decoding an older archive without package_version. A real project
declared 7.2.3 and produced a source archive, strict Cranelift binary and
explicit VM bundle that all separated 7.2.3 from the compiler version.
The archive CLI installed it as v7.2.3, and existing Windows live plugin
replacement plus ABI/target checks passed. Strict OpenSpec validated.
