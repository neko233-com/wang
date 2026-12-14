## Why

Windows 工具可写出带 UTF-8 BOM 的资源清单。原解析器把 U+FEFF 放入第一个键，两种入口都报告成功，却不能用 `atlas` 读到 `hero.png`，第二行重复的 `atlas` 也没有被识别。既有 order_report 示例同样把文件文本原样交给 yamlconfig，按固定名称读取 currency 和 orders。

## What Changes

在共享语法入口仅识别文档起始的单个 U+FEFF。保留调用者原始输入的字符预算，保留内嵌字符，给出首键确实需要以该字符开头时的引号写法。

## Impact

变更范围是 yamlconfig.wang、该包 Wang 测试、直接用户文档与 stdlib-serialization。已有不带标记的调用方式不变。无新依赖，不改读取文件、Json、Yaml 命名空间、语言或宿主。
