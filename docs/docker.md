# Container workflows

`wang docker` generates and drives a Docker image for a Wang package.

```powershell
wang docker init
wang docker build --tag wang-app:latest
wang docker run --tag wang-app:latest -- --port 8080
```

## `wang docker init`

Writes `Dockerfile` and `.dockerignore` to the package root. It refuses to
overwrite an existing `Dockerfile`.

The generated image is multi-stage:

1. `alpine` fetch stage downloads the release asset
   `wang-<version>-<arch>-unknown-linux-musl.tar.gz` from GitHub Releases.
   Docker's automatic `TARGETARCH` is mapped: `arm64` → `aarch64`, everything
   else defaults to `x86_64`.
2. Runtime stage installs CA certificates, copies the static `wang` binary, then
   copies the package and sets `ENTRYPOINT ["wang", "run", "."]`.

The image follows the build platform: `linux/amd64` uses
`x86_64-unknown-linux-musl`, `linux/arm64` uses
`aarch64-unknown-linux-musl`. Use `--runtime` to change the Alpine base image.

## `wang docker build`

Runs `docker build -t <tag> .` from the package root. A missing `Dockerfile`
is an error that points back to `wang docker init`.

## `wang docker run`

Runs `docker run --rm <tag> [args...]`. Program arguments after `--` are passed
to the image entrypoint, therefore to `wang run .`.

## Boundaries

- No OCI image builder is bundled; `docker` must be on `PATH`.
- `docker init` is verified on Windows. `docker build` / `docker run` are wired
  but were not executed on the development machine because Docker is not
  installed; treat them as `[partial]` until a Docker host records a real build.
- Only the server target is containerized. Android and iOS use `.wanglib`
  bundles instead.
- The generated Dockerfile downloads the published release matching the CLI
  version. If that release does not exist, run `wang docker init` from a version
  that does, or replace the download stage with a locally built musl binary.
