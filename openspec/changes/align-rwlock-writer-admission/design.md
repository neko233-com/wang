## Decisions

The VM protects readers, active writer and waiting writers under one state mutex with a condition variable. The freestanding Windows RW gate guards the same three values. Hosted POSIX already implements this admission rule. Nonpositive timeout means one attempt.
