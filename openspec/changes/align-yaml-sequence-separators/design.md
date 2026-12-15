## Design

The private dash-tail predicate first checks the ASCII dash and the presence
of a following scalar. It reads only that scalar and delegates to the
existing ASCII space predicate. The sequence detector still accepts a bare
dash; scalar handling still treats the bare dash according to its previous
context. Compact mappings and nested sequences keep the existing scalar
column calculation. Horizontal tabs after a dash do not grant permission to
use tabs for indentation or introduce visual tab-stop interpretation.

Budget checks still count the original document, and run before token or
container processing. Do not change the YAML document-marker, quote, BOM,
number, JSON, or host capability rules.
