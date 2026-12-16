## Units and rounding

Each v2 input score is a signed JSON integer in 0..10000 with an explicit basis-point field. Multiply by existing PLAN weights and retain the exact scores as basis-point ratios over 100 and 45. Divide only when generating two- and four-decimal percentage strings; nearest rounding uses ties up, without floating-point arithmetic.

Human estimates, contract counts and receipt evidence remain independent. Formal other-platform estimates require both Windows core inputs to reach 10000; passing that rule neither authenticates test evidence nor certifies readiness. Do not update PLAN values from this tool.
