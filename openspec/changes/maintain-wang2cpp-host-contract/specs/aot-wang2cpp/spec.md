## ADDED Requirements

### Requirement: wang2cpp 正式后端及游戏宿主契约

wang2cpp 与 Cranelift MUST 同步维护并分别对照解释器。CLI 保留 build-cpp 和 build --target native，常规 CI 必须覆盖 C++ 编译、执行和输出对照，不以生成源码代替运行。BlackEngine 使用的 `--emit-cpp --mode app --no-plugins` MUST 生成单个自包含 C++17 翻译单元，保留 `fn_m0__player_geometry`、`fn_m0__player_step` 等用户入口、WArgs / WValue 调用方式、注册函数与全局初始化入口。不得将此路径重定向到 Cranelift、VM 或 Wasm。 默认入口可按 `int main(int argc, char** argv)` 安全截断，前缀保留 w_meta_kind / w_meta_fields / w_meta_field_type 等宿主快照入口。

#### Scenario: 向生成文件追加宿主
- **WHEN** 用户入口包含两个 player 函数，宿主追加平台包装代码并调用它们
- **THEN** 同一翻译单元能被宿主编译器编译，参数与返回值正确；移动端工具链打包与真机执行须另验。

#### Scenario: 语言能力对齐
- **WHEN** 使用注解查询、扩展方法别名与有副作用的实参
- **THEN** C++ 编译产物和 VM 的输出、求值次数、顺序及退出码一致，不能以回退解释执行掩盖缺口。
