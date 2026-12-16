## Decision

Keep the VM's typed distinction between preflight and initialization. Only a checked initialization failure finalizes the JSON analysis sink. Main failures and initialization failures share the existing terminal snapshot writer, using the original Diagnostic vector and already recorded samples. The one-shot JSON command serializes its captured output in the ordinary stdout field and returns the existing runtime failure status. This does not change text-mode or live-server cold loading.

## Witness

A real checked initializer emits a marker, then raises a Wang failure. The command's stdout parses as one JSON object, the marker is safely embedded as text, the diagnostic points to the initializer, and the main row and its sentinel output are absent. A similar accepted source confirms that normal initializer and main output, exit status, and rows remain unchanged.
