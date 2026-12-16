use std::ops::Range;

use super::common::{TargetSpec, run_generator_matrix};
use crate::arch::x86::GENERATORS;

// 静态 musl 目标配合 qemu-i386，避免依赖宿主 32 位 glibc 动态加载器。
const TARGET: &str = "i686-unknown-linux-musl";
const LINKER: &str = "rust-lld";
const RUNNER: &str = "qemu-i386";
const SPEC: TargetSpec = TargetSpec {
    name: "x86_64-linux-cross-x86-linux-qemu",
    triple: Some(TARGET),
    linker: Some(LINKER),
    runner: Some(RUNNER),
    runner_args: &[],
    rustflags: &[],
    envs: &[],
};
const SAMPLES: usize = 4;
const COUNT_RANGE: Range<usize> = 1..16;
const GARBAGE_RANGE: Range<usize> = 1..32;
const ZERO_CASES: &[(usize, usize)] = &[(0, 0), (0, 8), (8, 0)];

#[test]
fn platform_matrix() {
    run_generator_matrix(
        SPEC,
        GENERATORS,
        SAMPLES,
        COUNT_RANGE,
        GARBAGE_RANGE,
        ZERO_CASES,
    );
}
