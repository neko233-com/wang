# Windows preflight evidence

NEKO233 actual fresh Windows CLI: the normal foundation scopes pass, and a separate temporary copy missing the IR capability scope is rejected before any test invocation. Compared all existing gate steps: only OpenSpec and formatting moved; validation counts and generation of the stable same-SHA evidence are unchanged except for the new consistency precheck. No full suite, release or cross-platform run from this isolated change.
