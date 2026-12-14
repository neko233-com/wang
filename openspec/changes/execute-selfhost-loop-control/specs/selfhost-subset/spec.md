## ADDED Requirements

### Requirement: S1-local-mutation — 子集变量与整数
纯 Wang 子集解释器 MUST 支持已声明的 var 简单变量赋值和整数 +=、-=、*=、/=、%=，右侧只执行一次。不可写绑定与零除必须报错。一元负号和逻辑非优先于乘除取余。

#### Scenario: 负数余数
- **WHEN** 计算 var x = -17; x %= 5; return x;
- **THEN** 子集解释器两个阶段与宿主均返回 -2。

### Requirement: S2-loop-control — 循环控制流
break 与 continue MUST 穿透条件分支，仅影响最近的循环，不能跨函数。return、步数上限仍必须生效。

#### Scenario: 跳过偶数并提前停止
- **WHEN** 循环累加 1 至 9，跳过偶数并在 7 之前退出
- **THEN** 结果为 9；宿主 VM、原生子集解释器、完整 Wang 对照程序和预期文件一致。

### Requirement: S3-self-parse — 自解析回归
Windows x64 CLI MUST 能用解释器和原生后端运行 parse_only.wang，解析 selfhost 目录的六个直接子文件并产生相同摘要。不得把解析证明描述为编译器自举。

#### Scenario: 跨后端自解析
- **WHEN** 以相同顺序输入 lexer、parser、eval、modules、main、parse_only 源文件
- **THEN** 两次运行退出 0，各有六条文件摘要，逐字节一致。
