# yamlconfig：应用配置读取

**已写待验**。用 [Wang 源码](../crates/wang-core/stdlib/yamlconfig.wang) 解析单份配置，通过现有 Json API 读取。无需外部依赖，不新增宿主原语。正式 `Yaml.Parse` 和 `Yaml.Stringify` 不变。

```wang
import yamlconfig;

fn main() {
    let cfg = yamlconfig.parse("shop:\n  currency: CNY\n  price: '19.99'\n");
    Io.Println(Json.AsString(Json.Get(cfg, "shop.price")));
}
```

## parse(text: string) -> json

- 根从第 0 列开始。支持映射、序列、序列中的行内首键、独立标量，以及空集合 `[]` 和 `{}`。同一层只能有一种容器，缩进使用空格，最多 64 层。允许独立的文档起止行 `---` 和 `...`。
- 行首或空白之后的 `#` 开始注释，引号内和 URL 片段中的井号保留。单引号内用两个单引号表示一个；双引号按 JSON 转义。映射键按字面文本处理，不拆分点号。
- 空文档、空值、`~`、`null` 为空。布尔和 null 接受全小写、首字母大写或全大写。无多余前导零的十进制数支持符号、小数和指数。编号、金额和大整数建议加引号以保持原文。
- 重复键、非法缩进、混合容器、多文档、标签、锚点、别名、块标量和非空流式集合不支持。结构错误通过 Panic 给出行号；数字和双引号解码失败沿用 Json 错误。不是通用 YAML 读写器。
- 不自行读文件、启动网络或读取环境。受限项目应授权包和使用到的 Json、List、Map、Panic、ToString 等能力。没有导入时无需加载包源码；实际跨后端输出和产物裁剪留到集中验收。

[包用例](../crates/wang-core/stdlib/tests/yamlconfig.test.wang) · [应用示例](../examples/tests.test.wang)
