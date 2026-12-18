# flags：命令行参数解析

**已写待验**。直接 `import flags;`，无需声明外部依赖。解析器只接收已分词的参数，不处理 shell 引号、不读取环境、不负责打印或退出。取进程参数用 `os.args()`，终端渲染用 [cli](./cli.md)。完整消费者见[订单报表](../examples/order_report/README.md)。

```wang
import flags;

fn main() {
    let p = flags.parser("build [options] FILE");
    p.flag("verbose", "v", "Show steps");
    p.many("define", "D", "KEY=VALUE", "Set property");
    p.option("output", "o", "PATH", "Output file");
    p.require("output");

    let args = p.parse(["-vDmode=fast", "-D", "tag=a=b", "--output=a b", "--", "-input"]);
    if (!args.ok) {
        Io.Println(args.error);
        Io.Println(p.usage());
        return;
    }
    Io.Println(args.all("define").Join(", ")); // mode=fast, tag=a=b
    Io.Println(args.get_or("output", ""));     // a b
    Io.Println(args.positionals.Get(0));        // -input
}
```

## 定义和读取

- `flags.parser(usage: string) -> Parser`。长名区分大小写，首字符为 ASCII 字母，其后可用 ASCII 字母、数字、连字符和下划线。短名为单个 ASCII 字母，空串表示没有短名。注册名不含前导减号。重复名称、非法名称、空白值标签和要求未定义项必填均为定义错误，触发 Panic。
- `flag(name, short, help)` 注册一次性开关，`option(name, short, label, help)` 注册单值，`many` 同签名但允许重复。仅 `many` 可重复，长短别名算同一项。`require(name)` 按长名要求出现，显式空串和 false 也算出现。业务值合法性由调用方检查。
- `usage()` 返回按注册顺序排列的文本，不附末尾换行。不会自动注册或特殊处理帮助项。
- `parse(argv: ReadOnlyList<string>) -> Parsed` 接受数组或列表，不含程序名。可复用解析器，返回的 `positionals` 保序。`has(name)` 判断是否提供，`enabled(name)` 判断值是否为 true，`get_or(name, fallback)` 取最后一个值，仅缺项时返回默认值；`all(name)` 返回全部值的独立列表，缺项为空。均按长名查询。

## 分词与失败

- `--name=value`、`--name value`、`-ovalue`、`-o=value`、`-o value` 均可用。短选项可组合，首个带值选项消费组内剩余内容。开关单独出现时为 true，显式布尔值仅接受等号后的 `true` 或 `false`。
- 位置参数可穿插选项。单个 `-` 和负十进制数（含科学计数法）保留原文；其他以减号开头的值用等号或短选项紧贴形式。独立 `--` 后的所有参数都作为位置参数。
- 成功时 `ok=true`、`index=-1`。失败时 `ok=false`，`error` 不包含用户传入的值，结果没有部分数据。`code` 为 `unknown`、`duplicate`、`missing_value`、`boolean` 或 `required`。前四者的 `index` 为出错选项从零开始的下标；缺必填项按注册顺序报告第一项，索引为参数总数。

## 依赖与验收

[源码](../crates/wang-core/stdlib/Flags.wang) 使用字符串、List、Map 和 Panic；不需要文件、进程、网络权限或其他内置包，无全局初始化和反射保留根。仅导入 flags 的归档应只含入口及 flags 模块。未导入时不应打入用户程序。归档测试不替代原生裁剪检查。平台无关；解释器、原生后端、归档、权限及裁剪均待集中验收，Wasm 为实验目标。
