The existing cold local flow asks for a candidate set when it sees a checked
binding or replacement source. The Boolean selector uses the ordered
`MatchPlan` and exact types from that same checker run. It only recognizes
two unguarded arms: a Boolean literal first and its opposite or a final
wildcard second. Both result expressions have the same checked interface.

The existing short-circuit Boolean proof can rule out one arm. Every
remaining arm must independently pass the existing complete direct class
literal check. Only its checked declaration key is joined. If the shape
or any reachable arm cannot be proved, the module adds no new candidate
fact; in particular it does not build an open dispatch set from partial
evidence. A replacement of a previously tracked local still obeys the
old assignment/fallback rule.

The original expression walker still visits subjects and reachable arm
operands, and the checked backends still select and dispatch on the real
object. The new proof neither executes constructors nor expands what
runtime dispatch, aliases, guards, erased values or foreign calls may do.
