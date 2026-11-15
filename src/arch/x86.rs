// x86.rs
use crate::utils::rand_bytes;
use lib_unknown::rand::core::{choose, random, random_range, shuffle};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

pub fn rand_anti(count: u8, garbage: u8) -> TokenStream2 {
    let mut fnc = vec![pushret, pushret2, jump, call];
    let mut ts = TokenStream2::new();
    for _ in 0..count {
        shuffle(&mut fnc);
        ts.extend(fnc[0]((garbage as f32 * random_range(0.5f32..1.5)) as u8));
    }
    ts
}

pub fn pushret(size: u8) -> TokenStream2 {
    let size = size.max(1) as usize;

    const REGS: &[&str] = &["eax", "ecx", "edx"];
    let reg = *choose(REGS).unwrap_or(&"eax");

    match random::<bool>() {
        true => {
            let pop_len = 1usize;
            let push_len = 1usize;
            let add_len = 7usize;
            let ret_len = 1usize;

            let offset = (pop_len + push_len + add_len + ret_len + size + 1) as u32;
            let bytes = rand_bytes(size);

            quote! {
                #[cfg(target_arch = "x86")]
                unsafe {
                    ::core::arch::asm!(
                        "call 2f",
                        "2:",
                        concat!("pop ", #reg),
                        concat!("push ", #reg),
                        concat!(".byte 0x81, 0x04, 0x24\n.4byte ", #offset),
                        "ret",
                        concat!(".byte ", #bytes),
                        ".byte 0xe8",
                        out(#reg) _,
                    );
                }
            }
        }
        false => {
            let bytes = rand_bytes(size);

            quote! {
                #[cfg(target_arch = "x86")]
                unsafe {
                    ::core::arch::asm!(
                        "call 2f",
                        "2:",
                        concat!("pop ", #reg),
                        concat!("push ", #reg),
                        ".byte 0x81, 0x04, 0x24",
                        ".long 3f - 2b + 1",
                        "ret",
                        concat!(".byte ", #bytes),
                        "3:",
                        ".byte 0xe8",
                        out(#reg) _,
                    );
                }
            }
        }
    }
}

pub fn pushret2(size: u8) -> TokenStream2 {
    let size = size.max(2) as usize;

    let regs = shuffle(["eax", "ecx", "edx"]);
    let reg1 = regs[0];
    let reg2 = regs[1];
    let reg3 = regs[2];
    let reg4 = reg1; // x86 只有 3 个 caller-saved，退出后 reg1 已无用，直接复用

    let size1 = (size / 2).max(1);
    let size2 = (size - size1).max(1);
    let loop_count = random_range(3u64..=6);

    let bytes1 = rand_bytes(size1);
    let bytes2 = rand_bytes(size2);

    let use_sub_negative: bool = random();
    let (mod_stack_5, mod_stack_7) = if use_sub_negative {
        (
            ".byte 0x81, 0x2c, 0x24\n.long -(5f - 8b)",
            ".byte 0x81, 0x2c, 0x24\n.long -(7f - 8b + 1)",
        )
    } else {
        (
            ".byte 0x81, 0x04, 0x24\n.long 5f - 8b",
            ".byte 0x81, 0x04, 0x24\n.long 7f - 8b + 1",
        )
    };

    // 唯一保留 format! 的地方：pop 重复次数是运行时值，concat! 无法表达
    let stack_cleanup = if loop_count <= 4 {
        (0..loop_count)
            .map(|_| format!("pop {reg4}"))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        let offset = loop_count * 4; // 4 字节/槽，不是 8
        format!("lea esp, [esp + {offset}]")
    };

    quote! {
        #[cfg(target_arch = "x86")]
        unsafe {
            ::core::arch::asm!(
                concat!("xor ", #reg3, ", ", #reg3),
                "call 4f",
                "2:",
                "call 8f",
                "8:",
                concat!("pop ", #reg1),
                "3:",
                concat!("mov ", #reg2, ", ", #loop_count),
                concat!("sub ", #reg2, ", 1"),
                concat!("test ", #reg2, ", 0"),
                "jnz 3b",
                concat!("push ", #reg1),
                concat!("add ", #reg3, ", 1"),
                concat!("cmp ", #reg2, ", ", #reg3),
                "jz 6f",
                #mod_stack_5,
                "ret",
                concat!(".byte ", #bytes1),
                "4:",
                concat!("sub ", #reg3, ", 1"),
                "jnz 2b",
                "5:",
                "call 3b",
                "6:",
                #mod_stack_7,
                "ret",
                concat!(".byte ", #bytes2),
                "7:",
                ".byte 0xe8",
                #stack_cleanup,
                out(#reg1) _,
                out(#reg2) _,
                out(#reg3) _,
            );
        }
    }
}

pub fn jump(_size: u8) -> TokenStream2 {
    let nop1 = if random() { "nop" } else { "" };
    let nop2 = if random() { "nop" } else { "" };

    quote! {
        #[cfg(target_arch = "x86")]
        unsafe {
            core::arch::asm!(
            "jz 3f",
            #nop1,
            "jnz 2f",
            ".byte 0xe8",
            "2:",
            #nop2,
            "3:"
            );
        }
    }
}

pub fn call(_size: u8) -> TokenStream2 {
    const REGS: &[&str] = &["eax", "ecx", "edx"];
    let reg = *choose(REGS).unwrap_or(&"eax");

    quote! {
        #[cfg(target_arch = "x86")]
        unsafe {
            core::arch::asm!(
                "call 2f",
                "2:",
                concat!("pop ", #reg),
                out(#reg) _,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lib_unknown::dyntest::{DnyTask, dny_run_batch_use_cache};
    use lib_unknown::rand::core::random;

    #[test]
    fn test_all() {
        let cargo_config = r#"
[build]
target = "i686-unknown-linux-gnu"
"#;

        let task = vec![
            DnyTask::new(
                "pushret",
                format!(
                    "fn main() {{ {} println!(\"hello x86 pushret\"); {} }}",
                    pushret(random()),
                    pushret(random()),
                ),
            )
            .with_cargo_config(cargo_config),
            DnyTask::new(
                "pushret2",
                format!(
                    "fn main() {{ {} println!(\"hello x86 pushret2\"); {} }}",
                    pushret2(random()),
                    pushret2(random()),
                ),
            )
            .with_cargo_config(cargo_config),
            DnyTask::new(
                "call",
                format!(
                    "fn main() {{ {} println!(\"hello x86 call\"); {} }}",
                    call(random()),
                    call(random()),
                ),
            )
            .with_cargo_config(cargo_config),
            DnyTask::new(
                "jump",
                format!(
                    "fn main() {{ {} println!(\"hello x86 jump\"); {} }}",
                    jump(random()),
                    jump(random()),
                ),
            )
            .with_cargo_config(cargo_config),
        ];

        for _ in 0..5 {
            dny_run_batch_use_cache(
                task.clone(),
                None,
                None,
                Some(Box::new(|tag, ret| {
                    println!("###### {} ######\n{}", tag, ret);
                })),
            )
            .iter()
            .for_each(|r| assert!(r.1.ok));
        }
    }
}
