## Why

业务需要安全地区分 URL 分隔符、表单文本和原始字节。现有外部 wang-url 不应成为读取应用参数的必装依赖。

## What Changes

新增两个按需加载的纯 Wang 包 utf8 与 uri、订单链接示例和跨后端回归。无语言或原语变更，不重定向外部包。

## Capabilities

### New Capabilities
- `stdlib-utf8`: scalar codec and incremental validation
- `stdlib-uri`: HTTP references, resolution and form data

## Impact

内置包目录、标准库、示例、策略与归档用例。
