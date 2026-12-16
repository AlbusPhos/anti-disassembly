// x86.rs
use crate::arch::x86_shared::{self, Arch};
use crate::arch::{GeneratorEntry, MAX_SIZE};
use lib_unknown::rand::core::{choose, random, random_range, shuffle};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

pub const GENERATORS: &[GeneratorEntry] = &[
    (pushret, "pushret"),
    (pushret2, "pushret2"),
    (jump, "jump"),
    (call, "call"),
    (opaque_rogue, "opaque_rogue"),
    (opaque_math, "opaque_math"),
    (nop_overlap, "nop_overlap"),
    (nop_bridge, "nop_bridge"),
    (delayed_trap, "delayed_trap"),
    (ret_bridge, "ret_bridge"),
    (exotic_nop, "exotic_nop"),
];

pub fn opaque_rogue(size: usize) -> TokenStream2 {
    x86_shared::opaque_rogue(Arch::X86, size)
}

pub fn opaque_math(size: usize) -> TokenStream2 {
    x86_shared::opaque_math(Arch::X86, size)
}

pub fn nop_overlap(size: usize) -> TokenStream2 {
    x86_shared::nop_overlap(Arch::X86, size)
}

pub fn nop_bridge(size: usize) -> TokenStream2 {
    x86_shared::nop_bridge(Arch::X86, size)
}

pub fn delayed_trap(size: usize) -> TokenStream2 {
    x86_shared::delayed_trap(Arch::X86, size)
}

pub fn ret_bridge(size: usize) -> TokenStream2 {
    x86_shared::ret_bridge(Arch::X86, size)
}

pub fn exotic_nop(size: usize) -> TokenStream2 {
    x86_shared::exotic_nop(Arch::X86, size)
}

pub fn jump(size: usize) -> TokenStream2 {
    x86_shared::jump(Arch::X86, size)
}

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

pub fn pushret(size: usize) -> TokenStream2 {
    let size = size.clamp(1, MAX_SIZE);

    const REGS: &[&str] = &["eax", "ecx", "edx"];
    let reg = *choose(REGS).unwrap_or(&"eax");

    match random::<bool>() {
        true => {
            let pop_len = 1usize;
            let push_len = 1usize;
            let add_len = 7usize;
            let ret_len = 1usize;

            let offset = (pop_len + push_len + add_len + ret_len + size + 1) as u32;
            let bytes = x86_shared::rogue_bytes(Arch::X86, size);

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
            let bytes = x86_shared::rogue_bytes(Arch::X86, size);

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

pub fn pushret2(size: usize) -> TokenStream2 {
    let size = size.clamp(2, MAX_SIZE);

    let regs = shuffle(["eax", "ecx", "edx"]);
    let reg1 = regs[0];
    let reg2 = regs[1];
    let reg3 = regs[2];
    let reg4 = reg1; // x86 只有 3 个 caller-saved，退出后 reg1 已无用，直接复用

    let size1 = (size / 2).max(1);
    let size2 = (size - size1).max(1);
    let loop_count = random_range(3u64..=6);

    let bytes1 = x86_shared::rogue_bytes(Arch::X86, size1);
    let bytes2 = x86_shared::rogue_bytes(Arch::X86, size2);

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

pub fn call(_size: usize) -> TokenStream2 {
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
