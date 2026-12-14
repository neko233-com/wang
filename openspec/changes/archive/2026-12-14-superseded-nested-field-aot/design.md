The wrapper owns a shared pointer to mutable object storage. Binding a temporary WValue for the duration of the call suffices; no deep copies, const_cast, host substitutions or changes to w_obj_slot. Existing receiver type and readonly checks stay in the same helper.

## Exit behavior

Clang C++17 compilation then succeeded, but the standalone Emscripten Node program printed the correct result and failed on exit with "thread constructor failed". Joining unconditionally started every worker even if no work had ever been submitted. Split passive pool storage from the starting accessor. Join reads the same atomic pending counter, waits as before for submitted work and never starts a worker. This does not add browser thread support.
