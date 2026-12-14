## 1. Add one checked success-return destination

- [x] Recognize the exact typed return form, preserve matching Err and validate only lossless Ok widening.
- [x] Reuse the existing propagation execution and normal cleanup in VM and Cranelift.
- [x] Test signed/unsigned/bool edges, argument order, terminal flow and unsupported positions with the Windows affected suite.
