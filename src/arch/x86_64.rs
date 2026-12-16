// x86_64.rs
use crate::arch::x86_shared::{self, Arch, red_zone_asm};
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
    x86_shared::opaque_rogue(Arch::X86_64, size)
}

pub fn opaque_math(size: usize) -> TokenStream2 {
    x86_shared::opaque_math(Arch::X86_64, size)
}

pub fn nop_overlap(size: usize) -> TokenStream2 {
    x86_shared::nop_overlap(Arch::X86_64, size)
}

pub fn nop_bridge(size: usize) -> TokenStream2 {
    x86_shared::nop_bridge(Arch::X86_64, size)
}

pub fn delayed_trap(size: usize) -> TokenStream2 {
    x86_shared::delayed_trap(Arch::X86_64, size)
}

pub fn ret_bridge(size: usize) -> TokenStream2 {
    x86_shared::ret_bridge(Arch::X86_64, size)
}

pub fn exotic_nop(size: usize) -> TokenStream2 {
    x86_shared::exotic_nop(Arch::X86_64, size)
}

pub fn jump(size: usize) -> TokenStream2 {
    x86_shared::jump(Arch::X86_64, size)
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

    const REGS: &[&str] = &["rax", "rcx", "rdx", "r8", "r9", "r10", "r11"];
    let reg = *choose(REGS).unwrap_or(&"rax");

    let (red1, red2) = red_zone_asm();

    match random::<bool>() {
        true => {
            let push_len = match reg {
                "r8" | "r9" | "r10" | "r11" => 2usize,
                _ => 1usize,
            };
            let offset = (push_len + 8 + 1 + size + 1) as u64;
            let bytes = x86_shared::rogue_bytes(Arch::X86_64, size);

            quote! {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    ::core::arch::asm!(
                        #red1,
                        concat!("lea ", #reg, ", [rip + 0]"),
                        concat!("push ", #reg),
                        concat!(".byte 0x48, 0x81, 0x04, 0x24\n.4byte ", #offset),
                        "ret",
                        concat!(".byte ", #bytes),
                        ".byte 0xe8",
                        #red2,
                        out(#reg) _,
                    );
                }
            }
        }
        false => {
            let bytes = x86_shared::rogue_bytes(Arch::X86_64, size);

            quote! {
                #[cfg(target_arch = "x86_64")]
                unsafe {
                    ::core::arch::asm!(
                        #red1,
                        concat!("lea ", #reg, ", [rip]"),
                        "2:",
                        concat!("push ", #reg),
                        ".byte 0x48, 0x81, 0x04, 0x24",
                        ".long 3f-2b + 1",
                        "ret",
                        concat!(".byte ", #bytes),
                        "3:",
                        ".byte 0xe8",
                        #red2,
                        out(#reg) _,
                    );
                }
            }
        }
    }
}

pub fn pushret2(size: usize) -> TokenStream2 {
    let size = size.clamp(2, MAX_SIZE);

    let regs = shuffle(["rax", "rcx", "rdx", "r8", "r9", "r10", "r11"]);
    let reg1 = regs[0];
    let reg2 = regs[1];
    let reg3 = regs[2];
    let reg4 = regs[3];

    let size1 = (size / 2).max(1);
    let size2 = (size - size1).max(1);

    let loop_count = random_range(3u64..=6);

    let bytes1 = x86_shared::rogue_bytes(Arch::X86_64, size1);
    let bytes2 = x86_shared::rogue_bytes(Arch::X86_64, size2);

    // sub [rsp], -imm 等价于 add [rsp], imm
    let use_sub_negative: bool = random();
    let (mod_stack_5, mod_stack_7) = if use_sub_negative {
        (
            ".byte 0x48, 0x81, 0x2c, 0x24\n.long -(5f - 3b)",
            ".byte 0x48, 0x81, 0x2c, 0x24\n.long -(7f - 3b + 1)",
        )
    } else {
        (
            ".byte 0x48, 0x81, 0x04, 0x24\n.long 5f - 3b",
            ".byte 0x48, 0x81, 0x04, 0x24\n.long 7f - 3b + 1",
        )
    };

    let stack_cleanup = if loop_count <= 4 {
        (0..loop_count)
            .map(|_| format!("pop {reg4}"))
            .collect::<Vec<_>>()
            .join("\n")
    } else {
        let offset = loop_count * 8;
        format!("lea rsp, [rsp + {offset}]")
    };

    let (red1, red2) = red_zone_asm();

    quote! {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            ::core::arch::asm!(
                #red1,
                concat!("xor ", #reg3, ", ", #reg3),
                "call 4f",
                "2:",
                concat!("lea ", #reg1, ", [rip]"),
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
                #red2,
                out(#reg1) _,
                out(#reg2) _,
                out(#reg3) _,
                out(#reg4) _,
            );
        }
    }
}

pub fn call(_size: usize) -> TokenStream2 {
    const REGS: &[&str] = &["rax", "rcx", "rdx", "r8", "r9", "r10", "r11"];
    let reg = *choose(REGS).unwrap_or(&"rax");
    let nop1 = if random() { "nop" } else { "" };
    let nop2 = if random() { "nop" } else { "" };

    let (red1, red2) = red_zone_asm();

    quote! {
        #[cfg(target_arch = "x86_64")]
        unsafe {
            core::arch::asm!(
                #red1,
                "call 2f",
                #nop1,
                ".byte 0xe8",
                "2:",
                concat!("pop ", #reg),
                #nop2,
                #red2,
                out(#reg) _,
            );
        }
    }
}
