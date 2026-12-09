# Wang for VS Code

Wang 语言（`.wang`）的语法高亮扩展。零运行时依赖，仅提供 TextMate 语法（grammar）与语言配置，不含 LSP。

- 扩展标识：`neko233-com.wang-lang`
- 版本：`0.1.0`
- 仓库：https://github.com/neko233-com/wang

## 高亮覆盖范围

| 类别 | 状态 | 说明 |
|---|---|---|
| 行注释 `//` | 支持 | `comment.line.double-slash.wang` |
| 块注释 `/* */` | 支持 | `comment.block.wang` |
| 普通字符串 `"..."` | 支持 | `string.quoted.double.wang` |
| 字符串插值 `{expr}` | 部分支持 | 内部仅基础高亮（标识符、数字、字符串、调用、运算符）；`punctuation.section.interpolation.*.wang` |
| 转义序列 | 支持 | `constant.character.escape.wang`（`\n \t \r \0 \\ \" \{ \} \u{...}`） |
| Raw string `r"..."` / `r#"..."#` | 支持 | `string.quoted.raw.wang`，不解析插值与转义 |
| 数字字面量 | 支持 | 十进制/浮点/指数/十六进制/二进制，`constant.numeric.wang` |
| 关键字 | 支持 | 词法关键字按下文 scope 分组着色；`async` / `await` 为前瞻性高亮（见下文说明） |
| 布尔字面量 | 支持 | `true` / `false`，`constant.language.boolean.wang` |
| 原始类型 | 支持 | `void bool i8 i16 i32 i64 u8 u16 u32 u64 f32 f64 string json` |
| 泛型容器 | 支持 | `List` / `Map` / `Set` / `Queue` |
| 类型上下文兜底 | 支持 | `:` 之后、`->` 之后、`new X`、`as X` 中的类型名 |
| 注解 `@name` / `@name(k = v, ...)` | 支持 | `storage.type.annotation.wang`；参数名 `variable.parameter.annotation.wang`，参数值支持数字/字符串/布尔 |
| 函数定义名 | 支持 | `fn` 之后，`entity.name.function.wang` |
| 类/结构体名 | 支持 | `class` / `struct` 之后，`entity.name.type.class.wang` |
| 字段名 | 支持 | 类体内 `name:`，`variable.other.property.wang` |
| 内置命名空间调用 | 支持 | `io fs os json yaml math time random net ws reflect list map set queue str.`，`support.function.builtin.wang` |
| 全局内置函数 | 支持 | `panic` / `assert` / `assert_eq` |
| `self` | 支持 | 隐式绑定名，`variable.language.self.wang` |
| 运算符 | 支持 | `+ - * / % == != < <= > >= && || ! = += -= *= /= %= -> .. as` |
| 补全 / 跳转定义 / 重命名 / 诊断 | 不支持 | 未提供 LSP，见已知限制 |

## 关键字与 scope 分组

| scope | 关键字 |
|---|---|
| `keyword.declaration.fn.wang` | `fn` |
| `keyword.declaration.class.wang` | `class`, `struct` |
| `keyword.declaration.import.wang` | `import` |
| `keyword.declaration.extern.wang` | `extern` |
| `keyword.declaration.pub.wang` | `pub` |
| `keyword.declaration.hot.wang` | `hot` |
| `keyword.declaration.new.wang` | `new` |
| `keyword.declaration.async.wang` | `async`（前瞻性高亮） |
| `keyword.other.go.wang` | `go` |
| `keyword.control.wang` | `if`, `else`, `while`, `for`, `in`, `break`, `continue`, `return` |
| `keyword.control.await.wang` | `await`（前瞻性高亮） |
| `storage.type.wang` | `let`, `var` |

`go` 是词法层已保留的真实关键字（语法层协程尚在规划中），本扩展按关键字着色。
`hot var` 成对出现：`hot` 走 `keyword.declaration.hot.wang`，紧随其后的 `var` 走 `storage.type.wang`。

## 说明

- `self` 不是关键字：方法体内由解释器隐式注入，扩展不归入关键字，单独归入 `variable.language.self.wang`。
- `async` / `await` 按目标语法高亮（词法与语义实现见 `agent-rule/specs/async-await`，当前 `[planned]`），因此编辑器可能比编译器更早认识这两个词。

## 安装

### 方式一：安装打包产物（.vsix）

```powershell
code --install-extension wang-lang-0.1.0.vsix
```

### 方式二：复制扩展目录

将本目录整体复制到：

```
%USERPROFILE%\.vscode\extensions\wang-lang-0.1.0
```

重启 VS Code 后识别为本地扩展。

### 方式三：开发宿主调试

在 VS Code 中打开本目录，按 `F5` 启动扩展开发宿主（Extension Development Host），新窗口内即可加载 `.wang` 高亮。

## 打包

扩展本身零依赖，不需要 `npm install`。如需重新打包为 `.vsix`：

```powershell
npm i -g @vscode/vsce
cd editors\vscode
vsce package
```

产物为 `wang-lang-0.1.0.vsix`。

## 已知限制

- 无 LSP：没有代码补全、跳转定义、重命名、悬停文档与实时诊断。
- `.wanglib` 是编译产物（二进制），不作为源码高亮；相关命令见 `docs/packages.md` 与 `agent-rule/specs/wanglib-packaging/spec.md`（`[planned]`）。
- `async` / `await` 为前瞻性高亮：编译器词法与语义尚未实现（`[planned]`），编辑器先按目标语法着色。
- 插值表达式内部仅做基础高亮，嵌套调用与方法链不做完整语法解析。
- 语法高亮基于正则，不做语义级着色（未使用类型信息）。
