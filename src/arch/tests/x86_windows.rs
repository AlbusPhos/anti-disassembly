use std::ops::Range;

use super::common::{TargetSpec, run_generator_matrix};
use crate::arch::x86::GENERATORS;

// Windows x64 宿主可编译并原生运行 i686-pc-windows-msvc 目标（WOW64）。
const SPEC: TargetSpec = TargetSpec {
    name: "x86-windows-msvc",
    triple: Some("i686-pc-windows-msvc"),
    linker: None,
    runner: None,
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
