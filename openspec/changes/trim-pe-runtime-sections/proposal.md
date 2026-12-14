## Why

对象按需导入并不意味着最终 PE 已裁剪。自链仍合并所有运行时输入节和未定义符号，字节与时钟也会间接链接网络。

## What Changes

在自链布局前计算输入节闭包，分域绑定 Windows 原语并报告实际贡献。保持正式编译器为 Rust，不改变 Wang 语法和包 API。

## Impact

涉及 Windows x64 自链、内嵌运行时生成脚本、Cranelift 系统调用、打包清单、Wang 工具及回归。集中验收须先重建 COFF 运行时再构建 CLI。 Windows x64 发布任务也必须在 CLI 构建前重新生成资产，打包前运行自链示例。
