// x86_64.rs
use crate::utils::rand_bytes;
use lib_unknown::rand::core::{choose, random, random_range, shuffle};
use proc_macro2::TokenStream as TokenStream2;
use quote::quote;

#[inline]
fn red_zone_asm() -> (String, String) {
    if cfg!(feature = "red-zone-safety") {
        let size = 128 + 16 * random_range(0u32..=4);
        (
            format!("lea rsp, [rsp - {size}]"),
            format!("lea rsp, [rsp + {size}]"),
        )
    } else {
        ("".to_string(), "".to_string())
    }
}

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
            let bytes = rand_bytes(size);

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
            let bytes = rand_bytes(size);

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

pub fn pushret2(size: u8) -> TokenStream2 {
    let size = size.max(2) as usize;

    let regs = shuffle(["rax", "rcx", "rdx", "r8", "r9", "r10", "r11"]);
    let reg1 = regs[0];
    let reg2 = regs[1];
    let reg3 = regs[2];
    let reg4 = regs[3];

    let size1 = (size / 2).max(1);
    let size2 = (size - size1).max(1);

    let loop_count = random_range(3u64..=6);

    let bytes1 = rand_bytes(size1);
    let bytes2 = rand_bytes(size2);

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

pub fn jump(_size: u8) -> TokenStream2 {
    let nop1 = if random() { "nop" } else { "" };
    let nop2 = if random() { "nop" } else { "" };

    quote! {
        #[cfg(target_arch = "x86_64")]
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

#[cfg(target_arch = "x86_64")]
#[cfg(test)]
mod tests {
    use super::*;
    use lib_unknown::dyntest::{DnyTask, dny_run_batch_use_cache};
    use lib_unknown::rand::core::random;

    #[test]
    fn test_all() {
        let task = vec![
            DnyTask::new(
                "pushret",
                format!(
                    "fn main() {{ {} println!(\"hello\"); {} }}",
                    pushret(random()),
                    pushret(random()),
                ),
            ),
            DnyTask::new(
                "pushret2",
                format!(
                    "fn main() {{ {} println!(\"hello\"); {} }}",
                    pushret2(random()),
                    pushret2(random()),
                ),
            ),
            DnyTask::new(
                "call",
                format!(
                    "fn main() {{ {} println!(\"hello\"); {} }}",
                    call(random()),
                    call(random()),
                ),
            ),
            DnyTask::new(
                "jump",
                format!(
                    "fn main() {{ {} println!(\"hello\"); {} }}",
                    jump(random()),
                    jump(random()),
                ),
            ),
        ];

        (0..5).for_each(|_| {
            dny_run_batch_use_cache(
                task.clone(),
                None,
                None,
                Some(Box::new(|tag, ret| {
                    println!("###### {} ######\n{}", tag, ret);
                })),
            )
            .iter()
            .for_each(|r| assert!(r.1.ok, "Task {} failed: {:?}", r.0, r.1));
        });
    }
}
