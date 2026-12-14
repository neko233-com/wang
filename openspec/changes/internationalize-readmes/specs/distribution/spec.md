## ADDED Requirements

### Requirement: R9-readme-locales — 多语言入门与收录状态
根 README.md SHALL 保持英文，与 README-cn.md 和各本地化入口互相链接。各入口 MUST 区分源码版本和已发布版本，给出可运行示例、后端和热更限制、包依赖与测试方法。GitHub Linguist 申请准备 MUST 与实际提交、收录分开，不把生成语料、译文或用户邀请计为采用数量。

#### Scenario: 新读者从任意语言进入
- **WHEN** 读者从某个本地化 README 切换语言并按示例执行
- **THEN** 相对链接指向存在的文件，示例返回预期输出，实验性能力保留状态标记。
