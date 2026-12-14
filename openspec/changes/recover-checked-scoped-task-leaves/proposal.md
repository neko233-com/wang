# Recover errors in checked scoped Task leaves

The same bounded certificate used for ordinary unlinked Task leaves can prove
direct language failure and cleanup for `Task.LaunchScoped` on Windows x64 MSVC.
Use the existing linked fallible runtime entry at those exact sites, without
changing C, the Task ABI, the ordinary launch path or the wider explicit
`Task.LaunchFallible` contract.
