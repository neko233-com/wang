# container-workflows — `wang docker` 容器工作流

## Purpose

> 范围：`wang docker init/build/run` 的生成物、调用语义、外部 Docker 依赖与当前实机边界。
> 不含：镜像仓库推送、Kubernetes、多架构构建、移动端容器；移动端热更见 [`../mobile-hot-update/spec.md`](../mobile-hot-update/spec.md)。
> 实现：`crates/wang-cli/src/main.rs`（`cmd_docker_init` / `cmd_docker_build` / `cmd_docker_run`）；文档 [`../../../docs/docker.md`](../../../docs/docker.md)。

## 总览

| 需求 | 主题 | 状态 |
|---|---|---|
| R1-init | 多阶段 Dockerfile 与 `.dockerignore` 生成 | [implemented] |
| R2-build | `docker build` 调用与错误处理 | [partial]（已接线，本机无 Docker 未实机） |
| R3-run | `docker run --rm` 调用与参数透传 | [partial]（已接线，本机无 Docker 未实机） |
| R4-boundaries | 外部依赖、平台面与不承诺项 | [implemented] |

---

## Requirements

### Requirement: R1-init — 多阶段 Dockerfile 与 `.dockerignore` 生成 [implemented]

`wang docker init [PATH]` MUST 在 Wang 包根写入多阶段 `Dockerfile` 与 `.dockerignore`；`Dockerfile` MUST 先从 `x86_64-unknown-linux-musl` 发行包获取 `wang` 二进制，再复制到运行阶段；已存在的 `Dockerfile` MUST 拒绝覆盖并返回非 0。

#### Scenario: R1-init 场景
- **Given** 一个含 `wang.toml` 的包，**When** `wang docker init .`，**Then** 生成多阶段 `Dockerfile` 与 `.dockerignore`，退出码 0。
- **Given** 已有 `Dockerfile`，**When** 再次 `wang docker init .`，**Then** 不覆盖，stderr 含 `refusing to overwrite`，退出码非 0。

**R1-init 约束与验证依据**

- 依据：`main.rs::cmd_docker_init`；默认运行镜像 `alpine:3.20`，可用 `--runtime` 覆盖；`ARG WANG_VERSION` 取 CLI 自身版本。
- 约束：`PATH` 必须是可发现的 Wang 包，否则报 `not a Wang package`。
- 约束：`.dockerignore` 已存在时保留原文件，不覆盖。
- 实测：在临时包执行 `wang docker init`，生成 `Dockerfile` 与 `.dockerignore`；再次执行报 `Dockerfile already exists; refusing to overwrite`，退出码 1。

### Requirement: R2-build — `docker build` 调用与错误处理 [partial]

`wang docker build [PATH] --tag TAG` MUST 在包根执行 `docker build -t TAG .`；缺少 `Dockerfile` MUST 提示先运行 `wang docker init`；`docker` 不存在或构建失败 MUST 返回非 0 并带可诊断信息。

- 依据：`main.rs::cmd_docker_build` / `docker_root`
- 约束：Wang 不内嵌容器构建器，MUST 调用外部 `docker` 可执行文件。
- 约束：当前开发机无 Docker，仅验证到“外部命令缺失时明确报错”；完整构建未实机，不得写成已验证。
- 实测：无 Docker 环境执行返回 `cannot run docker: program not found`，退出码 1。

#### Scenario: R2-build 场景
- **Given** 包内无 `Dockerfile`，**When** `wang docker build .`，**Then** 报 `run \`wang docker init\` first`，退出码非 0。
- **Given** 已安装 Docker 且有 `Dockerfile`，**When** `wang docker build . --tag app:test`，**Then** 执行 `docker build -t app:test .`，成功退出码 0。

### Requirement: R3-run — `docker run --rm` 调用与参数透传 [partial]

`wang docker run [PATH] --tag TAG [-- ARGS...]` MUST 执行 `docker run --rm TAG ARGS...`；`--` 之后的参数 MUST 原样透传给容器内程序；缺少 `Dockerfile` MUST 与非 0 退出。

- 依据：`main.rs::cmd_docker_run`
- 约束：容器内入口由生成的 `Dockerfile` 决定，当前为 `wang run .`。
- 约束：当前开发机无 Docker，未实机验证 `run`；不得写成已跑通。
- 实测：无 Docker 环境返回 `cannot run docker: program not found`，退出码 1。

#### Scenario: R3-run 场景
- **Given** 已构建镜像 `app:test`，**When** `wang docker run . --tag app:test -- --port 8080`，**Then** 执行 `docker run --rm app:test --port 8080`。

### Requirement: R4-boundaries — 外部依赖、平台面与不承诺项 [implemented]

`wang docker` MUST 只生成 Linux/amd64 服务端镜像；MUST NOT 承诺镜像推送、编排、多架构或移动端容器；Docker 守护进程 MUST 由用户环境提供。

- 依据：生成的 Dockerfile 固定 `x86_64-unknown-linux-musl`；CLI 只封装 `docker build` / `docker run`
- 约束：非 Linux/amd64 目标需另行设计，不得暗示当前支持。
- 约束：移动端交付走平台标记的 `.wanglib`，不走容器镜像。
- 约束：CI 中若使用 `wang docker build`，runner MUST 预装 Docker。

#### Scenario: R4-boundaries 场景
- **Given** 用户要求 arm64 镜像，**When** 查看当前生成物，**Then** 明确只支持 `x86_64-unknown-linux-musl`，不生成 arm64 构建。
