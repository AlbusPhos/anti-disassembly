[![MSRV](https://img.shields.io/badge/MSRV-1.92.0-blue)](#平台与环境支持-platform-support)
[![Type](https://img.shields.io/badge/Type-Library-informational)](#快速开始-quick-start)
[![License](https://img.shields.io/github/license/AlbusPhos/anti-disassembly)](#开源协议-license)

# anti_disassembly

> **Polymorphic anti-disassembly junk code**

`anti_disassembly` 是一个 Rust 过程宏 crate。把 `anti_disassembly!(...)` 宏调用放进任意
函数体的语句位置，编译期即会随机生成一段"反反汇编"内联汇编代码块并注入到该处

## 快速开始 (Quick Start)

```toml
[dependencies]
anti_disassembly = { git = "https://github.com/AlbusPhos/anti-disassembly" }
```

在任意 `fn` 体内的语句位置调用宏：

```rust
use anti_disassembly::anti_disassembly;

fn main() {
    anti_disassembly!(count = 1, garbage = 4, arch = "x86_64");
    println!("done");
}
```

宏参数支持位置参数与命名参数，均可省略（详见 crate 文档）：

| 参数      | 类型          | 语义                                                    | 默认          |
|:----------|:--------------|:--------------------------------------------------------|:--------------|
| `count`   | `u8`          | 插入的混淆块数量                                        | 随机 `1..=3`  |
| `garbage` | `u8`          | 每块垃圾字节基准大小，按 0.5~1.5 倍随机缩放             | 随机 `3..=15` |
| `arch`    | 标识符/字符串 | `"x86"`、`"x86_64"` 或 `"aarch64"`；省略时同时生成三种架构的门控代码 | —             |



## 特性标志 (Feature Flags)

本项目支持以下 [Cargo features](https://doc.rust-lang.org/cargo/reference/features.html)：

| Feature           | 默认启用 | 依赖 | 说明                                                                           |
|:------------------|:--------:|:-----|:-------------------------------------------------------------------------------|
| `default`         |    ✅    | —    | 默认启用，无额外依赖                                                           |
| `red-zone-safety` |    ❌    | —    | x86_64 下让 gadget 先将 `rsp` 下移，避免 `push` 破坏 red zone 中溢出的局部变量 |

## 平台与环境支持 (Platform Support)

- **MSRV**：`1.92.0`
- **目标架构**：
  - `x86_64`：✅ 完整支持；
  - `x86`：✅ 完整支持；
  - `aarch64`：✅ 完整支持（Linux 下通过 `aarch64-unknown-linux-musl` + `qemu-aarch64` 矩阵验证）。

AArch64 生成器参考了 AppleReer/Anti-Disassembly-On-Arm64（MIT）、
und3ath/xollvm `ADec/Arch_AArch64.cpp`（Apache-2.0 WITH LLVM-exception）和
seifreed/r2morph（MIT）的花指令思路。

## 贡献 (Contributing)

欢迎提交 Issue 报告问题或发起 Pull Request 贡献代码！

提交 PR 前请确保在本地通过以下检查：

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings
cargo test --all-features
```

## 变更日志 (Changelog)

本项目遵循 [语义化版本 2.0.0 (SemVer)](https://semver.org/lang/zh-CN/) 规范。各版本的详细变更记录请查阅 [CHANGELOG.md](CHANGELOG.md)。

## 开源协议 (License)

本项目基于 [MPL-2.0](./LICENSE) 协议开源。除非另有明确声明，您提交的任何贡献默认按同等协议条款授权。
