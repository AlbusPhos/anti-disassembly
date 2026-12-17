//! AArch64 anti-disassembly gadget emitters.

use super::{GeneratorEntry, MAX_SIZE};
use lib_unknown::rand::core::{choose, random, random_range, shuffle};
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::quote;
use syn::LitStr;

pub const GENERATORS: &[GeneratorEntry] = &[
    (pushret, "pushret"),
    (pushret2, "pushret2"),
    (jump, "jump"),
    (bogus_cf, "bogus_cf"),
    (fake_prologue, "fake_prologue"),
    (indirect_br, "indirect_br"),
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

const SCRATCH_REGS: &[&str] = &["x9", "x10", "x11", "x12", "x13", "x14", "x15"];

fn words_of(size: usize) -> usize {
    size.clamp(1, MAX_SIZE).div_ceil(4)
}

fn random_reg() -> &'static str {
    choose(SCRATCH_REGS).copied().unwrap_or("x9")
}

fn inst_lines(words: &[u32]) -> String {
    words
        .iter()
        .map(|word| format!(".inst 0x{word:08X}"))
        .collect::<Vec<_>>()
        .join("\n")
}

const FAKE_TEMPLATES: &[&[u32]] = &[
    &[0xd10043ff],             // sub sp, sp, #0x10
    &[0xa9bf7bfd],             // stp x29, x30, [sp, #-16]!
    &[0xf9400000],             // ldr x0, [x0]
    &[0xa9007bfd],             // stp x29, x30, [sp]
    &[0xd10083ff, 0xa9007bfd], // sub sp, sp, #0x20; stp x29, x30, [sp]
    &[0xa9be7bfd, 0x910003fd], // stp x29, x30, [sp, #-32]!; mov x29, sp
    &[0x94000001],             // bl +4
    &[0xf9000000],             // str x0, [x0]
    &[0xd61f0000],             // br x0
];

const FAKE_SINGLE_WORDS: &[u32] = &[
    0xd10043ff, // sub sp, sp, #0x10
    0xa9bf7bfd, // stp x29, x30, [sp, #-16]!
    0x910003fd, // mov x29, sp
    0xa8c17bfd, // ldp x29, x30, [sp], #16
    0xf9400000, // ldr x0, [x0]
    0xf9000000, // str x0, [x0]
    0x94000001, // bl +4
    0x14000001, // b +4
    0xd65f03c0, // ret
    0xd503201f, // nop
];

const STACK_TEMPLATES: &[&[u32]] = &[
    &[0xd10043ff],             // sub sp, sp, #0x10
    &[0xd10083ff],             // sub sp, sp, #0x20
    &[0xd10103ff],             // sub sp, sp, #0x40
    &[0x910043ff],             // add sp, sp, #0x10
    &[0xa9bf7bfd],             // stp x29, x30, [sp, #-16]!
    &[0xa9be7bfd],             // stp x29, x30, [sp, #-32]!
    &[0xa8c17bfd],             // ldp x29, x30, [sp], #16
    &[0xa8c27bfd],             // ldp x29, x30, [sp], #32
    &[0xd10083ff, 0xa9007bfd], // sub sp, sp, #0x20; stp x29, x30, [sp]
    &[0xa9bf7bfd, 0x910003fd], // stp x29, x30, [sp, #-16]!; mov x29, sp
    &[0xd4200000],             // brk #0
    &[0x00000000],             // udf #0
];

const STACK_SINGLE_WORDS: &[u32] = &[
    0xd10043ff, // sub sp, sp, #0x10
    0x910043ff, // add sp, sp, #0x10
    0xa9bf7bfd, // stp x29, x30, [sp, #-16]!
    0xa8c17bfd, // ldp x29, x30, [sp], #16
    0x910003fd, // mov x29, sp
    0xd65f03c0, // ret
    0xd4200000, // brk #0
    0x00000000, // udf #0
];

fn fill_words(templates: &[&[u32]], singles: &[u32], words: usize) -> Vec<u32> {
    let words = words.max(1);
    let mut out = Vec::with_capacity(words);
    while out.len() < words {
        let remaining = words - out.len();
        let candidates = templates
            .iter()
            .copied()
            .filter(|template| template.len() <= remaining)
            .collect::<Vec<_>>();
        if let Some(template) = choose(&candidates).copied() {
            out.extend_from_slice(template);
        } else {
            out.push(choose(singles).copied().unwrap_or(0xd503201f));
        }
    }
    out
}

fn fake_words(words: usize) -> Vec<u32> {
    fill_words(FAKE_TEMPLATES, FAKE_SINGLE_WORDS, words)
}

fn stack_words(words: usize) -> Vec<u32> {
    fill_words(STACK_TEMPLATES, STACK_SINGLE_WORDS, words)
}

fn emit(asm: String, outs: &[&str]) -> TokenStream2 {
    let asm = LitStr::new(&asm, Span::call_site());
    let out_tokens = outs
        .iter()
        .map(|reg| quote! { out(#reg) _ })
        .collect::<Vec<_>>();
    let body = if out_tokens.is_empty() {
        quote! { ::core::arch::asm!(#asm); }
    } else {
        quote! { ::core::arch::asm!(#asm, #(#out_tokens),*); }
    };

    quote! {
        #[cfg(target_arch = "aarch64")]
        unsafe {
            #body
        }
    }
}

pub fn pushret(size: usize) -> TokenStream2 {
    let n = words_of(size);
    let dead = inst_lines(&fake_words(n));
    let regs = shuffle(["x9", "x10", "x11", "x12", "x13", "x14", "x15"]);
    let reg1 = regs[0];
    let reg2 = regs[1];

    if random::<bool>() {
        // sp & 0xf == 0 because the AArch64 ABI keeps SP 16-byte aligned.
        let asm = format!(
            "adr {reg1}, 3f\nmov {reg2}, sp\nands {reg2}, {reg2}, #0xf\nadd {reg1}, {reg1}, {reg2}\nret {reg1}\n{dead}\n3:\nhint #36"
        );
        emit(asm, &[reg1, reg2])
    } else {
        let skip = (n * 4) as u32;
        let asm = format!(
            "adr {reg1}, 2f\nadd {reg1}, {reg1}, #{skip}\nret {reg1}\n2:\n{dead}\n3:\nhint #36"
        );
        emit(asm, &[reg1])
    }
}

pub fn pushret2(size: usize) -> TokenStream2 {
    let n = words_of(size).max(2);
    let size1 = (n / 2).max(1);
    let size2 = (n - size1).max(1);

    let regs = shuffle(["x9", "x10", "x11", "x12", "x13", "x14", "x15"]);
    let r1 = regs[0];
    let r2 = regs[1];
    let r3 = regs[2];
    let r4 = regs[3];

    let loop_count = random_range(3u8..=6);
    let g1 = inst_lines(&fake_words(size1));
    let g2 = inst_lines(&fake_words(size2));

    let asm = format!(
        "eor {r3}, {r3}, {r3}\nmov {r2}, #{loop_count}\nadr {r1}, 2f\nb 2f\n2:\nhint #36\nmov {r4}, sp\nands {r4}, {r4}, #1\nb.ne 2b\nadd {r3}, {r3}, #1\ncmp {r3}, {r2}\nb.eq 6f\nret {r1}\n{g1}\n6:\nhint #36\nadr {r1}, 7f\nret {r1}\n{g2}\n7:\nhint #36"
    );
    emit(asm, &[r1, r2, r3, r4])
}

pub fn jump(size: usize) -> TokenStream2 {
    let n = words_of(size);
    let dead = inst_lines(&fake_words(n));
    let pairs = [
        ("eq", "ne"),
        ("cs", "cc"),
        ("mi", "pl"),
        ("vs", "vc"),
        ("hi", "ls"),
        ("ge", "lt"),
        ("gt", "le"),
    ];
    let (first, second) = choose(&pairs).copied().unwrap_or(("eq", "ne"));
    let nop1 = if random::<bool>() { "nop" } else { "" };
    let nop2 = if random::<bool>() { "nop" } else { "" };

    let mut lines = vec![format!("b.{first} 3f")];
    if !nop1.is_empty() {
        lines.push(nop1.to_string());
    }
    lines.push(format!("b.{second} 2f"));
    lines.push(dead);
    lines.push("2:".to_string());
    if !nop2.is_empty() {
        lines.push(nop2.to_string());
    }
    lines.push("3:".to_string());
    emit(lines.join("\n"), &[])
}

pub fn bogus_cf(size: usize) -> TokenStream2 {
    let n = words_of(size).max(2);
    let body = inst_lines(&stack_words(n));
    let regs = shuffle(["x9", "x10", "x11", "x12", "x13", "x14", "x15"]);
    let r1 = regs[0];
    let r2 = regs[1];

    let mut lines = Vec::new();
    let mut outs = Vec::new();
    match random_range(0u8..3) {
        0 => {
            lines.push(format!("eor {r1}, {r1}, {r1}"));
            lines.push(format!("cbz {r1}, 2f"));
            outs.push(r1);
        }
        1 => {
            let imm = random_range(1u32..=0xFFFu32);
            lines.push(format!("mov {r2}, #{imm}"));
            lines.push(format!("cmp {r2}, #{imm}"));
            lines.push("b.eq 2f".to_string());
            outs.push(r2);
        }
        _ => {
            lines.push(format!("mov {r1}, sp"));
            lines.push(format!("ands {r1}, {r1}, #0xf"));
            lines.push("b.eq 2f".to_string());
            outs.push(r1);
        }
    }
    lines.push(body);
    lines.push("2:".to_string());
    emit(lines.join("\n"), &outs)
}

pub fn fake_prologue(size: usize) -> TokenStream2 {
    let n = words_of(size);
    let body = inst_lines(&fake_words(n));
    let reg = random_reg();
    emit(
        format!("eor {reg}, {reg}, {reg}\ncbz {reg}, 2f\n{body}\n2:"),
        &[reg],
    )
}

pub fn indirect_br(size: usize) -> TokenStream2 {
    let n = words_of(size);
    let reg = random_reg();
    let body = inst_lines(&fake_words(n));
    let asm = format!("adr {reg}, 2f\nbr {reg}\n{body}\n2:\nhint #36");
    emit(asm, &[reg])
}
