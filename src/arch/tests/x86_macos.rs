use std::ops::Range;

use super::common::{TargetSpec, run_generator_matrix};
use crate::arch::x86::GENERATORS;

// 现代 macOS 已移除 32 位程序运行支持，该文件仅能在历史 32 位 macOS 宿主上运行。
const SPEC: TargetSpec = TargetSpec::host("x86-macos");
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
