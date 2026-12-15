## 1. Implement bounded eight-aligned packed locals

- [x] 1.1 Carry exact alignment and recursive POD eligibility in the checked plan.
- [x] 1.2 Use separate aligned VM storage and check native stack alignment before use.
- [x] 1.3 Retain the existing bounds, evaluation, no-escape and copy rules.

## 2. Local acceptance

- [x] 2.1 Check actual VM allocation, storage marks, trap cleanup and capacity reuse.
- [x] 2.2 Compare source, source-free archive and actual Win64 PE with both strides and replacement behavior.
- [x] 2.3 Validate the change and foundation specification strictly. Record scope and receipts.
