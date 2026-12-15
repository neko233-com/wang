## Why

Normal builds perform a cold frontend check even if the native object cache is enabled. Editors need a bounded way to reuse the validated frontend between real native rebuilds.

## What Changes

- Accept a local Win64 console build session for one explicit package without plugins, hooks, hosted compiler overrides or persistent object cache.
- Revalidate current source and configuration, reuse only a genuine checked graph hit, stage the ordinary native build privately, and publish its PE and pack manifest.
- Keep existing build modes unchanged; no application launch, function-granular codegen, or transactional multi-file publication.

## Impact

- Specs: tooling-lsp.
- Add an opt-in production build route and one ownership-bounded native-link transcript.
