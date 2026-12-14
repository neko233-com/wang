## 1. Delivery
- [x] 1.1 Remove legacy export and route native builds directly.
- [x] 1.2 Add int32x4 and checked column access, catalog and tests.
- [ ] 1.3 Verify parity, failure cases and platform CI.
- [ ] 1.4 Migrate external engine packaging before claiming mobile readiness.

## 2. Foundation
- [x] 2.1 Separate nominal keys and logical layouts from display names and ABI.
- [x] 2.2 Support immutable scalar structs in VM and Cranelift and reject unsupported slots.
- [x] 2.3 Add effect checks and typed statement CFG inspection with versioned JSON.
- [x] 2.4 Define the 25 contract areas, status and migration criteria in contributor docs.
- [ ] 2.5 Replace independent execution lowering with a shared executable Typed IR.
