# Design

The Wang tool reads a wang-plan-estimate/1 JSON file, with fixed scope weights from PLAN §0. Human scores and formal contract counts are explicit; the tool cannot infer them from source, tests or files. One optional wang-local-ci/1 Windows receipt is accepted only when its commit and stable parity metadata match. It is listed, not authenticated. The filesystem policy is not changed.
