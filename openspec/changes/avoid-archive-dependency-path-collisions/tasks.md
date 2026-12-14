## 1. Reproduction and ownership

- [x] 1.1 Confirm that source runs but a successful library build creates duplicate keys on the Windows baseline.
- [x] 1.2 Limit the fix to ordinary archive naming. Keep the current ABI and duplicate refusal.

## 2. Implementation and acceptance

- [x] 2.1 Reserve occupied local folders before allocating external package roots in checked order.
- [x] 2.2 Cover both import orders, multiple roots and gaps, near matches, cold package-relative resolution, stable output and duplicate rejection.
- [x] 2.3 Validate this OpenSpec change and run the targeted archive test group.
- [x] 2.4 Verify source, library build and isolated cold execution with the integrated Windows CLI.
