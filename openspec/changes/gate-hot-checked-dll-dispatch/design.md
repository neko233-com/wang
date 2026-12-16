## Decision

Add a foreign-import effect at the resolved VM DLL dispatch site. Run the effect check before the checked import adapter, so it cannot bind a symbol, load a library, or invoke an export during preserving initialization. The distinct diagnostic uses the resolved DLL declaration's source span. The existing bare host callback gate and capability checks keep their prior order.

## Scope and proof

Do not infer purity or change runtime/native ABI eligibility. The focused Win64 fixture enters the real, harmless `GetCurrentProcessId` only during cold or committed execution. Preserving candidates that would call the real import or bind a missing library both receive the same gate diagnostic, preserving the old checked project, hot value, and reload count. A later preserving generation that calls the import only after publication succeeds.
