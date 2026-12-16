## Why

Forward retention paths answer why a module was loaded. They do not answer
which existing source consumers depend on a changed module. The checked
manifest already has the source graph; analyzing it in Wang avoids duplicating
compiler state or adding a host builtin.

## Scope

- Add a bounded reverse-dependency query to both source entries of
  `wang-retention`, reusing the normal CLI and Windows held-file reader.
- Preserve all existing manifest views and producer bytes. Do not invoke
  builds, open untrusted manifest paths, or infer precise rebuild invalidation.
- Retain small authored graph fixtures for the consolidated Windows campaign.
