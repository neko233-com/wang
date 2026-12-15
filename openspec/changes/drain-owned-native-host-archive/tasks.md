## 1. Explicit scoped runner

- [x] Keep legacy C paths on their original initialization and return policy.
- [x] Add the opt-in Rust runner, native-plugin cold worker guard, and completion receipt.
- [x] Add direct finite Rust host/archive fixtures for success, watched replacement and cold failure.

## 2. Windows evidence

- [x] Run the four focused host cases once with owned process scope and capture diagnostics.
- [x] Strictly validate this change and the canonical hot-reload spec.

## 3. Native-loader boundary

- [ ] Design and separately prove any full DLL retirement policy before integrating a native loader.