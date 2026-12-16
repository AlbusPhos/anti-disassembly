// Shared x86 / x86_64 Shroud-inspired overlap / opaque-predicate pattern emitters.

use lib_unknown::rand::core::{choose, fill_bytes, random, random_range};
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use syn::LitStr;

use crate::arch::MAX_SIZE;
use crate::utils::rand_bytes;

#[derive(Clone, Copy, Debug)]
pub(crate) enum Arch {
    X86,
    X86_64,
}

#[derive(Clone, Copy)]
struct RogueTemplate {
    opcode: &'static [u8],
    operand_len: usize,
}

const X86_REGS: &[&str] = &["eax", "ecx", "edx"];
const X86_64_REGS: &[&str] = &["rax", "rcx", "rdx", "r8", "r9", "r10", "r11"];

const X86_ROGUE_TEMPLATES: &[RogueTemplate] = &[
    RogueTemplate {
        opcode: &[0xE8],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0xE9],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0x68],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0xFF, 0x15],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0x0F, 0x0B],
        operand_len: 0,
    },
    RogueTemplate {
        opcode: &[0xCC],
        operand_len: 0,
    },
];

const X86_64_ROGUE_TEMPLATES: &[RogueTemplate] = &[
    RogueTemplate {
        opcode: &[0xE8],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0xE9],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0x68],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0x48, 0xB8],
        operand_len: 8,
    },
    RogueTemplate {
        opcode: &[0xFF, 0x15],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0x48, 0xC7, 0xC0],
        operand_len: 4,
    },
    RogueTemplate {
        opcode: &[0x0F, 0x0B],
        operand_len: 0,
    },
    RogueTemplate {
        opcode: &[0xCC],
        operand_len: 0,
    },
    RogueTemplate {
        opcode: &[0x48, 0x8D, 0x05],
        operand_len: 4,
    },
];

const FALLBACK_ROGUE_TEMPLATE: RogueTemplate = RogueTemplate {
    opcode: &[0xCC],
    operand_len: 0,
};

const LONG_NOPS: &[&[u8]] = &[
    &[0x90],
    &[0x66, 0x90],
    &[0x66, 0x66, 0x90],
    &[0x0F, 0x1F, 0x00],
    &[0x0F, 0x1F, 0x40, 0x00],
    &[0x0F, 0x1F, 0x44, 0x00, 0x00],
    &[0x66, 0x0F, 0x1F, 0x44, 0x00, 0x00],
    &[0x0F, 0x1F, 0x80, 0x00, 0x00, 0x00, 0x00],
    &[0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
    &[0x66, 0x0F, 0x1F, 0x84, 0x00, 0x00, 0x00, 0x00, 0x00],
];

fn regs(arch: Arch) -> &'static [&'static str] {
    match arch {
        Arch::X86 => X86_REGS,
        Arch::X86_64 => X86_64_REGS,
    }
}

fn random_reg(arch: Arch) -> &'static str {
    let pool = regs(arch);
    choose(pool).unwrap_or(&pool[0])
}

fn two_random_regs(arch: Arch) -> (&'static str, &'static str) {
    let first = random_reg(arch);
    loop {
        let second = random_reg(arch);
        if second != first {
            break (first, second);
        }
    }
}

pub(crate) fn format_bytes(bytes: &[u8]) -> String {
    assert!(!bytes.is_empty());
    bytes
        .iter()
        .map(|byte| format!("0x{byte:02X}"))
        .collect::<Vec<_>>()
        .join(", ")
}

fn rogue_templates(arch: Arch) -> &'static [RogueTemplate] {
    match arch {
        Arch::X86 => X86_ROGUE_TEMPLATES,
        Arch::X86_64 => X86_64_ROGUE_TEMPLATES,
    }
}

/// 生成恰好 `len` 字节的结构化 rogue 字节序列。
///
/// 与纯随机字节不同，序列优先以会“吞掉后续字节”的 x86/x86_64
/// opcode 开头（CALL/JMP/PUSH/MOV/UD2/INT3 等）。
pub(crate) fn rogue_bytes(arch: Arch, len: usize) -> String {
    let len = len.clamp(1, MAX_SIZE);
    let templates = rogue_templates(arch);
    let mut bytes = Vec::with_capacity(len);

    while bytes.len() < len {
        let remaining = len - bytes.len();
        let candidates = templates
            .iter()
            .filter(|template| template.opcode.len() + template.operand_len <= remaining)
            .collect::<Vec<_>>();
        let template = choose(&candidates)
            .copied()
            .unwrap_or(&FALLBACK_ROGUE_TEMPLATE);

        let mut sequence = Vec::with_capacity(template.opcode.len() + template.operand_len);
        sequence.extend_from_slice(template.opcode);
        if template.operand_len > 0 {
            let mut operands = vec![0u8; template.operand_len];
            fill_bytes(&mut operands);
            sequence.extend_from_slice(&operands);
        }
        let take = sequence.len().min(remaining);
        bytes.extend_from_slice(&sequence[..take]);
    }

    format_bytes(&bytes)
}

fn emit(arch: Arch, asm: &str, outs: &[&str]) -> TokenStream2 {
    let asm = LitStr::new(asm, Span::call_site());
    let out_tokens = outs
        .iter()
        .map(|reg| quote! { out(#reg) _ })
        .collect::<Vec<_>>();

    let body = if out_tokens.is_empty() {
        quote! { ::core::arch::asm!(#asm); }
    } else {
        quote! { ::core::arch::asm!(#asm, #(#out_tokens),*); }
    };

    match arch {
        Arch::X86 => quote! {
            #[cfg(target_arch = "x86")]
            unsafe {
                #body
            }
        },
        Arch::X86_64 => quote! {
            #[cfg(target_arch = "x86_64")]
            unsafe {
                #body
            }
        },
    }
}

/// Shroud RET/NOP 桥接模式使用的 x86_64 red-zone 保护。
pub(crate) fn red_zone_asm() -> (String, String) {
    if cfg!(feature = "red-zone-safety") {
        let size = 128 + 16 * random_range(0u32..=4);
        (
            format!("lea rsp, [rsp - {size}]"),
            format!("lea rsp, [rsp + {size}]"),
        )
    } else {
        (String::new(), String::new())
    }
}

/// Shroud 策略 0~9 风格：不透明谓词/互补跳转 + 结构化 rogue bytes。
pub(crate) fn opaque_rogue(arch: Arch, size: usize) -> TokenStream2 {
    let rogue = rogue_bytes(arch, size);
    let reg = random_reg(arch);
    let imm = random_range(1u32..=0x7FFF_FFFFu32);

    let (asm, outs): (String, Vec<&str>) = match random_range(0u8..9) {
        0 => (
            format!("xor {reg}, {reg}\njz 2f\n.byte {rogue}\n2:"),
            vec![reg],
        ),
        1 => (
            format!("sub {reg}, {reg}\njnz 2f\njmp 3f\n2:\n.byte {rogue}\n3:"),
            vec![reg],
        ),
        2 => (
            format!("stc\njnc 2f\njmp 3f\n2:\n.byte {rogue}\n3:"),
            vec![],
        ),
        3 => (format!("clc\njc 2f\njmp 3f\n2:\n.byte {rogue}\n3:"), vec![]),
        4 => (
            format!("mov {reg}, {imm}\ntest {reg}, {reg}\njz 2f\njmp 3f\n2:\n.byte {rogue}\n3:"),
            vec![reg],
        ),
        5 => (
            format!("and {reg}, 0\njnz 2f\njmp 3f\n2:\n.byte {rogue}\n3:"),
            vec![reg],
        ),
        6 => (
            format!("xor {reg}, {reg}\njz 2f\njnz 2f\n.byte {rogue}\n2:"),
            vec![reg],
        ),
        7 => (format!("jmp 2f\n.byte {rogue}\n2:"), vec![]),
        _ => (
            format!("xor {reg}, {reg}\ncmp {reg}, {reg}\njne 2f\njmp 3f\n2:\n.byte {rogue}\n3:"),
            vec![reg],
        ),
    };

    emit(arch, &asm, &outs)
}

/// Shroud 12 个 predicate builder 中适合内联汇编化的数学恒等式。
pub(crate) fn opaque_math(arch: Arch, size: usize) -> TokenStream2 {
    let rogue = rogue_bytes(arch, size);
    let (r1, r2) = two_random_regs(arch);
    let imm = random_range(0x100u32..=0x7FFF_FFFFu32);
    let rot = random_range(1u32..=31u32);

    let (asm, outs): (String, Vec<&str>) = match random_range(0u8..4) {
        // x * (x + 1) 恒为偶数
        0 => (
            format!(
                "mov {r1}, {imm}\nmov {r2}, {r1}\nadd {r2}, 1\nimul {r1}, {r2}\nand {r1}, 1\njz 2f\n.byte {rogue}\n2:"
            ),
            vec![r1, r2],
        ),
        // x + (~x + 1) == 0
        1 => (
            format!(
                "mov {r1}, {imm}\nmov {r2}, {r1}\nnot {r2}\nadd {r2}, 1\nadd {r1}, {r2}\njz 2f\n.byte {rogue}\n2:"
            ),
            vec![r1, r2],
        ),
        // rotate left then right 回到原值
        2 => (
            format!(
                "mov {r1}, {imm}\nrol {r1}, {rot}\nror {r1}, {rot}\ncmp {r1}, {imm}\njz 2f\n.byte {rogue}\n2:"
            ),
            vec![r1],
        ),
        // x & ~x == 0
        _ => (
            format!(
                "mov {r1}, {imm}\nmov {r2}, {r1}\nnot {r2}\nand {r1}, {r2}\ntest {r1}, {r1}\njz 2f\n.byte {rogue}\n2:"
            ),
            vec![r1, r2],
        ),
    };

    emit(arch, &asm, &outs)
}

/// 不完整多字节 NOP 头 + 跳入其后的真实指令，形成双重解码。
pub(crate) fn nop_overlap(arch: Arch, size: usize) -> TokenStream2 {
    let size = size.clamp(1, MAX_SIZE);
    let prefixes = "0x66, ".repeat(size % 8);
    let reg = random_reg(arch);
    let op = *choose(&["add", "sub", "xor", "and", "or"]).unwrap_or(&"add");
    let imm = random_range(0x100u32..=0x7FFF_FFFFu32);
    let asm = format!("jmp 2f\n.byte {prefixes}0x0F, 0x1F, 0x84, 0x00\n2:\n{op} {reg}, {imm}");
    emit(arch, &asm, &[reg])
}

fn nop_bytes(arch: Arch, len: usize) -> Vec<u8> {
    let len = len.clamp(1, MAX_SIZE);
    let mut sequences = LONG_NOPS.to_vec();
    if matches!(arch, Arch::X86_64) {
        sequences.push(&[0x48, 0x90]);
    }

    let mut bytes = Vec::with_capacity(len);
    while bytes.len() < len {
        let remaining = len - bytes.len();
        let candidates = sequences
            .iter()
            .filter(|seq| seq.len() <= remaining)
            .collect::<Vec<_>>();
        let sequence = match choose(&candidates).copied() {
            Some(sequence) => *sequence,
            None => &[0x90],
        };
        bytes.extend_from_slice(sequence);
    }
    bytes
}

/// Shroud 8/15 字节 NOP 控制流桥：真实路径直接 JMP 到桥后，中间 NOP/垃圾只留给反汇编器。
pub(crate) fn nop_bridge(arch: Arch, size: usize) -> TokenStream2 {
    let payload = format_bytes(&nop_bytes(arch, size));
    let asm = format!("jmp 2f\n.byte {payload}\n2:");
    emit(arch, &asm, &[])
}

/// Shroud 策略 23~34 风格：恒不执行的分支路径中放随机字节与 trap。
pub(crate) fn delayed_trap(arch: Arch, size: usize) -> TokenStream2 {
    let size = size.clamp(1, MAX_SIZE);
    let payload = rand_bytes(size);
    let reg = random_reg(arch);

    let (asm, outs): (String, Vec<&str>) = match random_range(0u8..4) {
        0 => (
            format!("xor {reg}, {reg}\njz 2f\n.byte {payload}, 0x0F, 0x0B\n2:"),
            vec![reg],
        ),
        1 => (
            format!("sub {reg}, {reg}\njnz 2f\njmp 3f\n2:\n.byte {payload}, 0x0F, 0x0B\n3:"),
            vec![reg],
        ),
        2 => (
            format!("stc\ncmc\njnc 2f\n.byte {payload}, 0xCC\n2:"),
            vec![],
        ),
        _ => (
            format!("clc\njnc 2f\n.byte {payload}, 0x0F, 0x0B\n2:"),
            vec![],
        ),
    };

    emit(arch, &asm, &outs)
}

/// Shroud 策略 40~45：通过 CALL 返回地址跳过不完整 NOP 头，进入隐藏在
/// displacement 中的真实指令；CALL/RET 保持栈平衡。
pub(crate) fn ret_bridge(arch: Arch, size: usize) -> TokenStream2 {
    let size = size.clamp(1, MAX_SIZE);
    let pad_len = size % 16 + 2;
    let mut pad_bytes = vec![0u8; pad_len];
    fill_bytes(&mut pad_bytes);
    let pad = format_bytes(&pad_bytes);

    let mut asm = String::new();
    let mut red_zone_restore = None;
    let add_instruction = match arch {
        Arch::X86 => "add dword ptr [esp], 4",
        Arch::X86_64 => {
            let (red1, red2) = red_zone_asm();
            if !red1.is_empty() {
                asm.push_str(&red1);
                asm.push('\n');
                red_zone_restore = Some(red2);
            }
            "add qword ptr [rsp], 4"
        }
    };

    asm.push_str(&format!(
        "call 2f\n.byte 0x0F, 0x1F, 0x84, 0x00\n3:\njmp 4f\n.byte {pad}\n2:\n{add_instruction}\nret\n4:"
    ));
    if let Some(red2) = red_zone_restore {
        asm.push('\n');
        asm.push_str(&red2);
    }

    emit(arch, &asm, &[])
}

/// Shroud exotic NOP 的可移植子集：只播放可执行的安全 NOP 编码。
pub(crate) fn exotic_nop(arch: Arch, size: usize) -> TokenStream2 {
    let repeats = size.clamp(1, MAX_SIZE) % 4 + 1;
    let mut sequences = LONG_NOPS.to_vec();
    if matches!(arch, Arch::X86_64) {
        sequences.push(&[0x48, 0x90]);
    }

    let mut lines = Vec::with_capacity(repeats);
    for _ in 0..repeats {
        let sequence = *choose(&sequences).unwrap_or(&LONG_NOPS[0]);
        lines.push(format!(".byte {}", format_bytes(sequence)));
    }

    emit(arch, &lines.join("\n"), &[])
}

/// 互补条件跳转覆盖所有 flags 状态，同时保留原 flags。
pub(crate) fn jump(arch: Arch, size: usize) -> TokenStream2 {
    let rogue = rogue_bytes(arch, size);
    let pairs = [
        ("jz", "jnz"),
        ("jc", "jnc"),
        ("js", "jns"),
        ("jo", "jno"),
        ("jp", "jnp"),
    ];
    let (first, second) = pairs[random_range(0..pairs.len())];
    let nop1 = if random::<bool>() { "nop\n" } else { "" };
    let nop2 = if random::<bool>() { "nop" } else { "" };
    let asm = format!("{first} 3f\n{nop1}{second} 2f\n.byte {rogue}\n2:\n{nop2}\n3:");
    emit(arch, &asm, &[])
}
