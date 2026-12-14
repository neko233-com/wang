# 用 Wang 编写语言扩展插件

**已写待验。** 这一版扩展的是类型的方法集。作者写普通 Wang 函数，使用者选包、导入、调用，不需要改编译器。与 `--template plugin` 不同，`extension` 不加载本机动态库，不会在编译期执行插件，也不能注册新语法或替换解析器。

## 创建扩展

在同一父目录下创建扩展包和使用它的项目：

```powershell
wang new labels --template extension
wang test labels
wang new app
```

已有目录可用 `wang init labels --template extension`；有同名模板文件时拒绝覆盖。模板的 `labels/src/lib.wang`：

```wang
@extension("Wrap")
pub fn wrap_text(text: string, left: string, right: string) -> string {
    return left + text + right;
}
```

在 `app/wang.toml` 已有的 `[dependencies]` 表下加入一行，不要重复声明表：

```toml
labels = { path = "../labels" }
```

共享时也可使用普通 Git + tag 依赖。把 `app/src/main.wang` 替换为：

```wang
import labels;

fn main() {
    Io.Println("Wang".Wrap("[", "]"));
    Io.Println(labels.wrap_text("Wang", "[", "]"));
}
```

```powershell
wang run app
wang build-bin app --backend native --no-plugins -o build/app
```

预期两次输出 `[Wang]`。参数从左到右各求值一次，接收者是第一个参数。插件只有在调用点所需的类型与函数体均被 native 支持时才能原生编译。关闭热更宿主不会禁用这种源码扩展。 `wang build-cpp app --no-plugins -o build/cpp` 也必须使用相同的扩展目标和参数求值顺序。

## 作用域和错误

- 只写 `@extension` 时使用函数名。带别名时，只有别名参与点调用；限定调用仍用原函数名。只允许一个合法标识符，不能是关键字。
- 必须是有函数体、至少一个参数、公开、同步且非泛型的模块级函数。错误声明报 `E_EXTENSION_DECL`。
- 插件仅对声明模块和直接导入它的文件可见。间接导入不生效；重复导入同一模块的不同别名不造成歧义。旧的无注解 UFCS 不改变行为。
- 类型已有的方法优先，之后是本文件扩展，再是导入扩展。同级冲突报 `E_EXTENSION_AMBIGUOUS`，改用 `labels.wrap_text(...)` 等限定调用即可。
- 引用仍受普通模块策略约束，扩展不是沙箱。发布归档包含已加载模块源码；原生函数可达性按实际调用记录。不要把源码扩展与[运行中替换业务模块](hot-reload.md)混为一谈。
