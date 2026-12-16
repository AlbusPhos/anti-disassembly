// aarch64.rs

use super::{GeneratorEntry, MAX_SIZE};
use lib_unknown::rand::core::{choose, random, random_range, shuffle};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

pub const GENERATORS: &[GeneratorEntry] = &[
    (pushret, "pushret"),
    (pushret2, "pushret2"),
    (jump, "jump"),
    (call, "call"),
];

pub fn rand_anti(count: u8, garbage: u8) -> TokenStream2 {
    let mut fnc = GENERATORS.to_vec();
    let mut ts = TokenStream2::new();
    for _ in 0..count {
        shuffle(&mut fnc);
        let (generator, _) = fnc[0];
        ts.extend(generator(
            (garbage as f32 * random_range(0.5f32..1.5)) as usize,
        ));
    }
    ts
}

const TMP_REGS: &[&str] = &["x9", "x10", "x11", "x12", "x13", "x14", "x15"];

fn words_of(size: usize) -> usize {
    size.clamp(1, MAX_SIZE).div_ceil(4)
}

fn deceptive_garbage(words: usize) -> String {
    let mut instrs = Vec::with_capacity(words);
    let mut remaining = words;

    if remaining >= 2 {
        instrs.push(".inst 0xa9bf7bfd".to_string()); // stp x29, x30, [sp, #-16]!
        instrs.push(".inst 0x910003fd".to_string()); // mov x29, sp
        remaining -= 2;
    }

    while remaining > 0 {
        match random_range(0..=3) {
            0 => instrs.push(".inst 0xd503201f".to_string()), // nop
            1 => instrs.push(".inst 0xd65f03c0".to_string()), // ret x30
            2 => {
                let imm = random::<u32>() & 0x00ff_ffff;
                instrs.push(format!(".inst 0x{:08x}", 0x94000000 | imm)); // fake BL
            }
            _ => instrs.push(".inst 0x8b000000".to_string()), // add x0, x0, x0
        }
        remaining -= 1;
    }

    instrs.join("\n")
}

pub fn pushret(size: usize) -> TokenStream2 {
    let n = words_of(size);
    let garbage = deceptive_garbage(n);
    let regs = shuffle(["x9", "x10", "x11", "x12", "x13", "x14", "x15"]);
    let reg1 = regs[0];
    let reg2 = regs[1];

    match random::<bool>() {
        // 形态一：adr + sp 对齐不透明谓词（sp & 0xf 恒为 0）
        true => {
            quote! {
                #[cfg(target_arch = "aarch64")]
                unsafe {
                    ::core::arch::asm!(
                        concat!("adr ", #reg1, ", 3f"),
                        concat!("mov ", #reg2, ", sp"),
                        concat!("ands ", #reg2, ", ", #reg2, ", #0xf"),
                        concat!("add ", #reg1, ", ", #reg1, ", ", #reg2),
                        concat!("ret ", #reg1), // ret Rn，不碰 LR
                        #garbage,
                        "3:",
                        "hint #36", // bti j，ret 落地页
                        out(#reg1) _,
                        out(#reg2) _,
                    );
                }
            }
        }
        // 形态二：adr + add 偏移
        false => {
            let skip = (n * 4) as u32;
            debug_assert!(skip < 4096); // ADD imm12 上限

            quote! {
                #[cfg(target_arch = "aarch64")]
                unsafe {
                    ::core::arch::asm!(
                        concat!("adr ", #reg1, ", 2f"),
                        concat!("add ", #reg1, ", ", #reg1, ", #", #skip),
                        concat!("ret ", #reg1),
                        "2:",
                        #garbage,
                        "3:",
                        "hint #36", // bti j
                        out(#reg1) _,
                    );
                }
            }
        }
    }
}

pub fn pushret2(size: usize) -> TokenStream2 {
    let n = words_of(size).max(2);
    let size1 = (n / 2).max(1);
    let size2 = (n - size1).max(1);

    let regs = shuffle(["x9", "x10", "x11", "x12", "x13", "x14", "x15"]);
    let r1 = regs[0]; // 回跳/退出地址
    let r2 = regs[1]; // 循环上限
    let r3 = regs[2]; // 计数器
    let r4 = regs[3]; // 不透明谓词

    let loop_count = random_range(3u64..=6);
    let g1 = deceptive_garbage(size1);
    let g2 = deceptive_garbage(size2);

    quote! {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            ::core::arch::asm!(
                concat!("eor ", #r3, ", ", #r3, ", ", #r3),
                concat!("mov ", #r2, ", #", #loop_count),
                concat!("adr ", #r1, ", 2f"),
                "b 2f",
                "2:",
                "hint #36", // bti j
                concat!("mov ", #r4, ", sp"),
                concat!("ands ", #r4, ", ", #r4, ", #1"), // sp 16 对齐，恒 Z=1
                "b.ne 2b", // 永不成立，假回边
                concat!("add ", #r3, ", ", #r3, ", #1"),
                concat!("cmp ", #r3, ", ", #r2),
                "b.eq 6f", // 真退出
                concat!("ret ", #r1), // 伪返回到 2:
                #g1,
                "6:",
                "hint #36", // bti j
                concat!("adr ", #r1, ", 7f"),
                concat!("ret ", #r1),
                #g2,
                "7:",
                "hint #36", // bti j
                out(#r1) _,
                out(#r2) _,
                out(#r3) _,
                out(#r4) _,
            );
        }
    }
}

pub fn jump(size: usize) -> TokenStream2 {
    let n = words_of(size).max(1);
    let garbage = deceptive_garbage(n);
    let nop1 = if random() { "nop" } else { "" };
    let nop2 = if random() { "nop" } else { "" };

    quote! {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            ::core::arch::asm!(
                "b.eq 3f",
                #nop1,
                "b.ne 2f",
                #garbage,
                "2:",
                #nop2,
                "3:",
            );
        }
    }
}

pub fn call(_size: usize) -> TokenStream2 {
    let reg = *choose(TMP_REGS).unwrap_or(&"x9");

    match random::<bool>() {
        // 形态一：adr 取 PC，完全透明
        true => {
            quote! {
                #[cfg(target_arch = "aarch64")]
                unsafe {
                    ::core::arch::asm!(
                        concat!("adr ", #reg, ", 2f"),
                        "2:",
                        out(#reg) _,
                    );
                }
            }
        }
        // 形态二：bl 取 PC，手动存/恢复 LR
        false => {
            quote! {
                #[cfg(target_arch = "aarch64")]
                unsafe {
                    ::core::arch::asm!(
                        "str x30, [sp, #-16]!",
                        "bl 2f",
                        "2:",
                        "hint #34", // bti c，bl 落地页
                        concat!("mov ", #reg, ", x30"),
                        "ldr x30, [sp], #16",
                        out(#reg) _,
                    );
                }
            }
        }
    }
}
