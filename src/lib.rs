#![doc = include_str!("../README.md")]

mod arch;
mod utils;

use lib_unknown::rand::core::random_range;
use proc_macro::TokenStream;
use syn::parse::{Parse, ParseStream};
use syn::{Ident, LitInt, LitStr, Token};

struct Args {
    count: u8,
    garbage: u8,
    arch: Option<String>,
}

impl Default for Args {
    fn default() -> Self {
        Self {
            count: random_range(1..=3u8),
            garbage: random_range(3..=15u8),
            arch: None,
        }
    }
}

fn parse_arch(input: ParseStream<'_>) -> syn::Result<String> {
    let (arch_str, span) = if input.peek(LitStr) {
        let lit = input.parse::<LitStr>()?;
        (lit.value(), lit.span())
    } else if input.peek(Ident) {
        let ident = input.parse::<Ident>()?;
        (ident.to_string(), ident.span())
    } else {
        return Err(input.error(
            "expected string literal (e.g. `\"x86_64\"`) or identifier (e.g. `x86_64`) for `arch`",
        ));
    };

    match arch_str.as_str() {
        "x86" | "x86_64" | "aarch64" => Ok(arch_str),
        _ => Err(syn::Error::new(
            span,
            format!(
                "unsupported architecture `{arch_str}`, expected `x86`, `x86_64`, or `aarch64`"
            ),
        )),
    }
}

impl Parse for Args {
    fn parse(input: ParseStream<'_>) -> syn::Result<Self> {
        let mut args = Self::default();
        let mut seen_count = false;
        let mut seen_garbage = false;
        let mut seen_arch = false;
        let mut positional = 0usize;

        while !input.is_empty() {
            let is_named = {
                let fork = input.fork();
                fork.parse::<Ident>().is_ok() && fork.peek(Token![=])
            };

            if is_named {
                let ident: Ident = input.parse()?;
                let span = ident.span();
                let name = ident.to_string();
                input.parse::<Token![=]>()?;

                match name.as_str() {
                    "count" => {
                        if seen_count {
                            return Err(syn::Error::new(span, "duplicate argument `count`"));
                        }
                        args.count = input.parse::<LitInt>()?.base10_parse()?;
                        seen_count = true;
                    }
                    "garbage" => {
                        if seen_garbage {
                            return Err(syn::Error::new(span, "duplicate argument `garbage`"));
                        }
                        args.garbage = input.parse::<LitInt>()?.base10_parse()?;
                        seen_garbage = true;
                    }
                    "arch" => {
                        if seen_arch {
                            return Err(syn::Error::new(span, "duplicate argument `arch`"));
                        }
                        args.arch = Some(parse_arch(input)?);
                        seen_arch = true;
                    }
                    _ => {
                        return Err(syn::Error::new(
                            span,
                            format!(
                                "unknown argument `{name}`, expected `count`, `garbage`, or `arch`"
                            ),
                        ));
                    }
                }
            } else {
                if positional >= 3 {
                    return Err(input.error(
                        "too many positional arguments, expected at most `count, garbage, arch`",
                    ));
                }
                if positional == 0 {
                    if seen_count {
                        return Err(input.error("duplicate argument `count`"));
                    }
                    args.count = input.parse::<LitInt>()?.base10_parse()?;
                    seen_count = true;
                } else if positional == 1 {
                    if seen_garbage {
                        return Err(input.error("duplicate argument `garbage`"));
                    }
                    args.garbage = input.parse::<LitInt>()?.base10_parse()?;
                    seen_garbage = true;
                } else {
                    if seen_arch {
                        return Err(input.error("duplicate argument `arch`"));
                    }
                    args.arch = Some(parse_arch(input)?);
                    seen_arch = true;
                }
                positional += 1;
            }

            if input.is_empty() {
                break;
            }
            input.parse::<Token![,]>()?;
        }

        Ok(args)
    }
}

/// 在 `fn` 体内的语句位置插入一段编译期随机生成的反反汇编（anti-disassembly）内联汇编代码块。
///
/// 展开产物为一组执行型 `unsafe` 内联汇编 gadget（不透明谓词、栈上修改返回地址、
/// 误导性垃圾字节等），用于干扰线性扫描式反汇编器对真实代码的还原。gadget 的类型、
/// 寄存器分配与垃圾字节内容在每次编译时随机生成。
///
/// # 参数
///
/// 支持位置参数（`count, garbage, arch`）与命名参数（`count = ..., garbage = ..., arch = ...`），
/// 均可省略：
///
/// - `count`：插入的混淆块数量，默认随机 `1..=3`；
/// - `garbage`：每块垃圾字节基准大小，实际按 0.5~1.5 倍随机缩放，默认随机 `3..=15`；
/// - `arch`：目标架构，取 `"x86"`、`"x86_64"` 或 `"aarch64"`；省略时同时生成三种架构的
///   `#[cfg(target_arch)]` 门控代码，当前目标架构下仅激活对应一种。
///
/// 非法参数（重复参数、未知参数、数量超限、不支持的架构）会在编译期产生
/// `compile_error!`，不影响运行时行为。
///
///
/// # Safety（宏展开产物的边界说明）
///
/// 展开产物会真实执行：
///
/// 1. 只能出现在 `fn` 体内的语句位置；
/// 2. gadget 会改写栈上返回地址、clobber 条件标志寄存器，调用者保存寄存器已通过 `out` 声明；
/// 3. x86_64 下 gadget 的 `push` 会写入 red zone，若宿主函数将局部变量溢出到
///    red zone 可能被破坏；编译本 crate 时启用 `red-zone-safety` feature 可规避。
///
/// # Examples
///
/// ```rust
/// use anti_disassembly::anti_disassembly;
///
/// fn main() {
///     anti_disassembly!();                          // 全部参数随机
///     anti_disassembly!(2, 8, "x86_64");            // 位置参数
///     anti_disassembly!(count = 1, garbage = 4);    // 命名参数，架构随目标自动适配
///     println!("hello");
/// }
/// ```
#[proc_macro]
pub fn anti_disassembly(input: TokenStream) -> TokenStream {
    let args: Args = match syn::parse2(input.into()) {
        Ok(args) => args,
        Err(err) => return err.to_compile_error().into(),
    };
    arch::rand_anti(args.count, args.garbage, args.arch).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_defaults() {
        let args: Args = syn::parse_str("").unwrap();
        assert!((1..=3).contains(&args.count));
        assert!((3..=15).contains(&args.garbage));
        assert!(args.arch.is_none());
    }

    #[test]
    fn parse_named_and_positional() {
        let named: Args = syn::parse_str("count = 5, garbage = 9, arch = \"x86_64\"").unwrap();
        assert_eq!(named.count, 5);
        assert_eq!(named.garbage, 9);
        assert_eq!(named.arch.as_deref(), Some("x86_64"));

        let positional: Args = syn::parse_str("2, 7, x86").unwrap();
        assert_eq!(positional.count, 2);
        assert_eq!(positional.garbage, 7);
        assert_eq!(positional.arch.as_deref(), Some("x86"));

        let aarch64: Args = syn::parse_str("1, 4, aarch64").unwrap();
        assert_eq!(aarch64.arch.as_deref(), Some("aarch64"));
    }

    #[test]
    fn parse_rejects_invalid_args() {
        let cases = [
            ("foo = 1", "unknown argument `foo`"),
            ("count = 1, count = 2", "duplicate argument `count`"),
            ("1, count = 2", "duplicate argument `count`"),
            ("1, 2, \"x86\", 3", "too many positional arguments"),
            ("arch = riscv64", "unsupported architecture `riscv64`"),
            ("count = 256", "number too large"),
        ];
        for (input, expected) in cases {
            let err = match syn::parse_str::<Args>(input) {
                Ok(_) => panic!("input `{input}` unexpectedly parsed"),
                Err(err) => err.to_string(),
            };
            assert!(
                err.contains(expected),
                "input `{input}` error `{err}` missing `{expected}`"
            );
        }
    }

    #[test]
    fn arch_tokens_are_cfg_gated() {
        let x86: proc_macro2::TokenStream = arch::rand_anti(1, 4, Some("x86"));
        let x86 = x86.to_string();
        assert!(x86.contains("target_arch = \"x86\""));
        assert!(!x86.contains("target_arch = \"x86_64\""));

        let x86_64: proc_macro2::TokenStream = arch::rand_anti(1, 4, Some("x86_64"));
        let x86_64 = x86_64.to_string();
        assert!(x86_64.contains("target_arch = \"x86_64\""));
        assert!(!x86_64.contains("target_arch = \"x86\""));

        let aarch64: proc_macro2::TokenStream = arch::rand_anti(1, 4, Some("aarch64"));
        let aarch64 = aarch64.to_string();
        assert!(aarch64.contains("target_arch = \"aarch64\""));
        assert!(!aarch64.contains("target_arch = \"x86\""));

        let all: proc_macro2::TokenStream = arch::rand_anti(1, 4, None::<&str>);
        let all = all.to_string();
        assert!(all.contains("target_arch = \"x86_64\""));
        assert!(all.contains("target_arch = \"x86\""));
        assert!(all.contains("target_arch = \"aarch64\""));
    }
}
