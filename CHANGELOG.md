# Changelog

本文件记录本项目所有值得关注的变更。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [语义化版本 2.0.0](https://semver.org/lang/zh-CN/)。

> **版本号说明（0.x 阶段）**：在 1.0.0 发布之前，次版本号（`0.MINOR.0`）的变更
> 也可能包含破坏性改动，请留意标注为 **[BREAKING]** 的条目。

---

## [Unreleased]

## [0.1.2] - 2026-12-17

### Added

- 完整支持 `aarch64` 目标架构：`arch = "aarch64"` 以及在省略 `arch` 时生成
  `#[cfg(target_arch = "aarch64")]` 门控代码。
- 新增 AArch64 反反汇编生成器：`bogus_cf`、`fake_prologue`、`indirect_br`；
  并完善 `pushret`、`pushret2`、`jump`。
- 新增 Linux 下 `aarch64-unknown-linux-musl` + `qemu-aarch64` 跨架构测试矩阵与
  各生成器独立冒烟测试。

### Changed

- CI Linux 任务新增 `aarch64-unknown-linux-musl` 目标。
- `opaque_rogue` 移除纯无条件 `jmp` 弱变体，保留不透明谓词变体。
- AArch64 `fake_prologue` 仅保留不透明谓词变体，移除无条件 `b` 弱变体。

### Removed

- 移除无实际反反汇编效果的生成器：`exotic_nop`、`nop_bridge`、
  x86 `call`、AArch64 `call`、AArch64 `dead_data`、AArch64 `decoy_ret`。

## [0.1.1] - 2026-12-16

### Added

- 新增 反反汇编模式生成器：
  - `opaque_rogue`：互补/恒真条件跳转 + 结构化 rogue bytes；
  - `opaque_math`：`x*(x+1)` 偶数、`x + (~x + 1) == 0`、旋转往返等不透明谓词；
  - `nop_overlap`：不完整多字节 NOP 头 + 跳入其后的真实指令；
  - `nop_bridge`：NOP 控制流桥；
  - `delayed_trap`：不可达路径随机字节 + `UD2`/`INT3` trap；
  - `ret_bridge`：通过修改 `CALL` 返回地址跳入 NOP displacement 隐藏代码；
  - `exotic_nop`：可移植的长 NOP 编码池。
- 平台矩阵测试增加“all-generators”覆盖，保证生成器表中每个条目都在各目标平台真实编译执行。

### Changed

- 使用结构化的 `CALL/JMP/PUSH/MOV/UD2/INT3` rogue bytes 替代纯随机垃圾字节。
- `jump` 扩展为多组互补 `Jcc`（`jz/jnz`、`jc/jnc`、`js/jns`、`jo/jno`、`jp/jnp`），并支持 `size` 参数。
- 所有使用 `size` 参数的生成器统一将上界限制为 `1024`。
- 补充 x86_64 各生成器独立冒烟测试。
- CI 升级 `actions/checkout` 至 `v7`。

---

## [0.1.0] - 2026-11-15

首个公开版本。`anti_disassembly` 是一个 Rust 过程宏 crate：在任意 `fn` 体内的
语句位置调用 `anti_disassembly!(...)` 宏，编译期即会随机生成一段“反反汇编”
内联汇编代码块并注入到该处，用于干扰线性扫描式反汇编器对真实代码的还原。

### Added

- 过程宏 `anti_disassembly!(...)`：编译期随机生成执行型 `unsafe` 内联汇编
  gadget（不透明谓词、栈上修改返回地址、误导性垃圾字节等），并注入到宏调用处。
- 宏参数解析：支持位置参数与命名参数，均可省略——
  - `count`：插入的混淆块数量，默认随机 `1..=3`；
  - `garbage`：每块垃圾字节基准大小，按 0.5~1.5 倍随机缩放，默认随机 `3..=15`；
  - `arch`：目标架构，取 `"x86"` 或 `"x86_64"`；省略时同时生成两种架构的
    `#[cfg(target_arch)]` 门控代码，当前目标架构下仅激活对应一种。
- 非法参数校验：重复参数、未知参数、数量超限、不支持的架构均在编译期产生
  `compile_error!`，不影响运行时行为。
- Cargo feature `red-zone-safety`：x86_64 下让 gadget 先将 `rsp` 下移，避免
  `push` 破坏 red zone 中溢出的局部变量。
- 目标架构支持：`x86` 与 `x86_64` 完整支持（`aarch64` 预留，暂未开放）。
- MSRV：`1.92.0`（Rust edition 2024）。
- 基于 MPL-2.0 协议开源。

[Unreleased]: https://github.com/AlbusPhos/anti-disassembly/compare/v0.1.2...HEAD
[0.1.2]: https://github.com/AlbusPhos/anti-disassembly/releases/tag/v0.1.2
[0.1.1]: https://github.com/AlbusPhos/anti-disassembly/releases/tag/v0.1.1
[0.1.0]: https://github.com/AlbusPhos/anti-disassembly/releases/tag/v0.1.0
