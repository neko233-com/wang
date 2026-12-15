## 1. Source

- [x] 1.1 Add one resolved declaration check shared by checking, VM import and native lowering.
- [x] 1.2 Use an explicit result class and finish argument admission before symbol resolution.
- [x] 1.3 Reject failed borrowed conversions before callback dispatch, separately from DLL signatures.
- [x] 1.4 Separate the exact low-arity VM import gate from native declaration eligibility.

## 2. Windows evidence

- [x] 2.1 Check valid, unused invalid and excess declarations and exact source spans without loading a library.
- [x] 2.2 Check callback conversion and a healthy borrowed string callback.
- [x] 2.3 Run a healthy integer DLL control on the Windows VM and native backend.
- [x] 2.4 Verify unsupported VM shapes stop before an inert provider; run approved exact low-arity Win64 controls.
- [x] 2.5 Validate the scoped change and affected canonical specifications.
