#[allow(unused)]
mod aarch64;
#[cfg(test)]
mod tests;
mod x86;
mod x86_64;
mod x86_shared;
use proc_macro2::TokenStream as TokenStream2;

pub type GeneratorEntry = (fn(usize) -> TokenStream2, &'static str);

/// 生成器 `size` 参数的上界，避免生成超大汇编块。
pub const MAX_SIZE: usize = 1024;

pub fn rand_anti<S>(count: u8, garbage: u8, arch: Option<S>) -> TokenStream2
where
    S: std::ops::Deref<Target = str>,
{
    match arch.as_deref() {
        Some("x86") => x86::rand_anti(count, garbage),
        Some("x86_64") => x86_64::rand_anti(count, garbage),
        // Some("aarch64") => aarch64::rand_anti(count, garbage), // aarch64版本有效性暂未测试，暂不支持
        None | Some(_) => {
            let mut ts = TokenStream2::new();
            ts.extend(x86::rand_anti(count, garbage));
            ts.extend(x86_64::rand_anti(count, garbage));
            // ts.extend(aarch64::rand_anti(count, garbage));
            ts
        }
    }
}
