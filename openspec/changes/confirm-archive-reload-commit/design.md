## Design

Attach the archive install notice to the same pending candidate as the checked program, rather than emitting it in the observer thread. The private queue still supersedes an unconsumed candidate. Only a successful `load_with_policy` emits the attached notice before the VM restarts its main frame. The failed or superseded message is discarded with its candidate. Direct interpreter/embedding calls keep using their current API and have no extra success log.
