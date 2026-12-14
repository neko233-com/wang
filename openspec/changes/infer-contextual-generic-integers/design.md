## Design

Check every operand once in source order. Collect concrete signed or unsigned width per checked template slot before settling provisional integer literal expressions. Only previously accepted integer-literal forms may use this context. If a slot lacks a concrete integer operand, settle its literals individually as before. Other argument typing is unchanged, including existing checks for argument count, exact concrete equality and scalar domain.

Use ordinary integer coercion to check each literal's range before constructing the existing concrete specialization. Retain one checked instance per qualified declaration and concrete tuple, regardless of argument positions. No new AST form, IDE grammar, backend emitter, persistent identity or runtime representation is needed.
