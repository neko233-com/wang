## Decision

Use the existing lexer and parser behavior as source of truth. Keep the canonical token table and exact source spans in the existing lex contract tests, and cross-check its spellings with both active documents. Negative tests verify normal binding rejection and full-spelling hints; on NEKO233, actual VM and default standalone PE share the tested positive program, while both build frontends reject malformed usage before producing any image.

Do not turn contextual markers or known numeric short spellings into reserved words. In particular the current parser treats func as a marker only when it does not already start the direct call. The await syntax check remains distinct from what the scheduler can suspend.
